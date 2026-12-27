//! Latest-wins background workers for rendering and recovery writes; results carry a key and are dropped when stale.
use processcraft_core::{ids::ElementSelector, model::BpmnDocument};
use processcraft_render::{Appearance, BpmnViewport, HitGeometry, HitRegion, TextEngine, Viewport};
use std::sync::{Arc, Condvar, Mutex, mpsc};

pub enum RenderTarget {
    Diagram {
        document: Arc<BpmnDocument>,
        diagram: ElementSelector,
        view: Viewport,
        /// Attribute overlay (view state, never saved); its spec is part of the job key.
        overlay: Option<Arc<processcraft_core::overlay::Overlay>>,
    },
    /// A whole process map, at most `width` pixels wide and `max_scale` pixels per unit.
    /// Its hit regions are in pixels.
    Map {
        map: Arc<processcraft_core::process_map::ProcessMap>,
        width: f32,
        max_scale: f32,
    },
}
pub struct RenderJob {
    pub key: String,
    pub target: RenderTarget,
    pub appearance: Appearance,
    /// Woken when the result is ready, so it is shown without a polling loop.
    pub context: egui::Context,
}
pub struct RenderResult {
    pub key: String,
    pub result: Result<(egui::ColorImage, Vec<HitRegion>), String>,
}
pub struct Renderer {
    pending: Arc<(Mutex<Option<RenderJob>>, Condvar)>,
    results: mpsc::Receiver<RenderResult>,
}
impl Renderer {
    pub fn new() -> Self {
        let pending: Arc<(Mutex<Option<RenderJob>>, Condvar)> =
            Arc::new((Mutex::new(None), Condvar::new()));
        let worker = pending.clone();
        let (tx, results) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut fonts = TextEngine::new();
            loop {
                let job = {
                    let (lock, ready) = &*worker;
                    let mut slot = lock.lock().unwrap();
                    while slot.is_none() {
                        slot = ready.wait(slot).unwrap();
                    }
                    slot.take().unwrap()
                };
                let result = match &job.target {
                    RenderTarget::Diagram {
                        document,
                        diagram,
                        view,
                        overlay,
                    } => BpmnViewport::build_with_overlay(
                        document,
                        diagram,
                        job.appearance,
                        &mut fonts,
                        "Noto Sans",
                        *view,
                        overlay.as_deref(),
                    )
                    .map(|v| (v.pixels, v.hits)),
                    RenderTarget::Map {
                        map,
                        width,
                        max_scale,
                    } => {
                        processcraft_render::build_map(map, job.appearance, &mut fonts, "Noto Sans")
                            .and_then(|m| {
                                let (w, h) = (m.scene.width(), m.scene.height());
                                // A very tall map is drawn at the largest scale the raster allows.
                                let fit = (16.0 * 1024.0 * 1024.0 / (w * h)).sqrt() * 0.99;
                                let scale = (width / w).min(*max_scale).min(fit).min(16384.0 / h);
                                let mut hits = m.hits;
                                for hit in &mut hits {
                                    if let HitGeometry::Shape(b) = &mut hit.geometry {
                                        for side in
                                            [&mut b.x, &mut b.y, &mut b.width, &mut b.height]
                                        {
                                            *side *= f64::from(scale);
                                        }
                                    }
                                }
                                Ok((m.scene.rasterize(scale)?, hits))
                            })
                    }
                }
                .map(|(pixels, hits)| {
                    let size = [pixels.width() as usize, pixels.height() as usize];
                    // tiny-skia pixels are premultiplied (and opaque here: the raster starts
                    // white and paints opaque colors), so this is a plain copy off the UI thread.
                    let image = egui::ColorImage::from_rgba_premultiplied(size, &pixels.take());
                    (image, hits)
                })
                .map_err(|e| e.to_string());
                let result = RenderResult {
                    key: job.key,
                    result,
                };
                publish(result, &tx, || job.context.request_repaint());
            }
        });
        Self { pending, results }
    }
    pub fn submit(&self, job: RenderJob) {
        let (lock, ready) = &*self.pending;
        *lock.lock().unwrap() = Some(job);
        ready.notify_one();
    }
    pub fn poll(&self) -> Option<RenderResult> {
        self.results.try_recv().ok()
    }
}

pub fn is_current(result_key: &str, current_key: &str) -> bool {
    result_key == current_key
}

#[cfg(test)]
mod lifecycle {
    #[test]
    fn stale_render_is_discarded() {
        assert!(!super::is_current("session-a:1:light", "session-a:2:light"));
        assert!(!super::is_current("session-a:2:light", "session-b:2:light"));
        assert!(super::is_current("session-b:2:dark", "session-b:2:dark"));
    }
}

fn enqueue_latest<T>(slot: &(Mutex<Option<T>>, Condvar), value: T) {
    let (lock, ready) = slot;
    *lock.lock().unwrap() = Some(value);
    ready.notify_one();
}
/// Hand a worker result to the UI, then wake it: the next frame finds the result.
fn publish<T>(value: T, tx: &mpsc::SyncSender<T>, wake: impl FnOnce()) {
    if tx.send(value).is_ok() {
        wake();
    }
}

#[cfg(test)]
mod render_wake_tests {
    #[test]
    fn render_result_is_published_before_waking_the_ui() {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let mut woken = false;
        super::publish("frame", &tx, || {
            assert_eq!(rx.try_recv().unwrap(), "frame");
            woken = true;
        });
        assert!(woken);
    }
}
fn publish_recovery_result(
    result: Result<(), String>,
    tx: &mpsc::SyncSender<String>,
    wake: impl FnOnce(),
) {
    if let Err(error) = result {
        let _ = tx.try_send(error);
    }
    wake();
}
pub struct RecoveryJob {
    pub project: Arc<processcraft_core::model::ProjectData>,
    pub origin: processcraft_io::recovery::RecoveryOrigin,
    pub generation: u64,
    pub context: egui::Context,
}
pub struct RecoveryWriter {
    pending: Arc<(Mutex<Option<RecoveryJob>>, Condvar)>,
    errors: mpsc::Receiver<String>,
}
impl RecoveryWriter {
    pub fn new() -> Self {
        let pending: Arc<(Mutex<Option<RecoveryJob>>, Condvar)> =
            Arc::new((Mutex::new(None), Condvar::new()));
        let worker = pending.clone();
        let (tx, errors) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            loop {
                let job = {
                    let (lock, ready) = &*worker;
                    let mut slot = lock.lock().unwrap();
                    while slot.is_none() {
                        slot = ready.wait(slot).unwrap();
                    }
                    slot.take().unwrap()
                };
                let result =
                    processcraft_io::recovery::RecoveryStore::new(crate::jobs::recovery_location())
                        .and_then(|store| store.write(&job.project, job.origin, job.generation));
                publish_recovery_result(result.map(|_| ()).map_err(|e| e.to_string()), &tx, || {
                    job.context.request_repaint()
                });
            }
        });
        Self { pending, errors }
    }
    pub fn submit(&self, job: RecoveryJob) {
        enqueue_latest(&self.pending, job);
    }
    pub fn error(&self) -> Option<String> {
        self.errors.try_recv().ok()
    }
}

#[cfg(test)]
mod lifecycle_recovery_queue {
    #[test]
    fn recovery_queue_coalesces() {
        use std::sync::{Arc, Barrier, Condvar, Mutex};
        let slot = Arc::new((Mutex::new(None), Condvar::new()));
        let barrier = Arc::new(Barrier::new(2));
        let worker_slot = slot.clone();
        let worker_barrier = barrier.clone();
        let worker = std::thread::spawn(move || {
            worker_barrier.wait();
            worker_slot.0.lock().unwrap().take()
        });
        super::enqueue_latest(&slot, 1);
        super::enqueue_latest(&slot, 2);
        barrier.wait();
        assert_eq!(worker.join().unwrap(), Some(2));
    }
}

#[cfg(test)]
mod recovery_wake_tests {
    #[test]
    fn failure_is_published_before_waking_the_ui() {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        super::publish_recovery_result(Err("failure".into()), &tx, || {
            assert_eq!(rx.try_recv().unwrap(), "failure")
        });
    }
}

/// Model validation off the UI thread; only the latest submitted snapshot is checked.
pub struct DiagnosticsWorker {
    pending: Arc<(Mutex<Option<DiagnosticsJob>>, Condvar)>,
    results: mpsc::Receiver<((String, u64), Vec<processcraft_core::Diagnostic>)>,
}
struct DiagnosticsJob {
    key: (String, u64),
    project: Arc<processcraft_core::model::ProjectData>,
    context: egui::Context,
}
impl DiagnosticsWorker {
    pub fn new() -> Self {
        let pending: Arc<(Mutex<Option<DiagnosticsJob>>, Condvar)> =
            Arc::new((Mutex::new(None), Condvar::new()));
        let worker = pending.clone();
        let (tx, results) = mpsc::channel();
        std::thread::spawn(move || {
            loop {
                let job = {
                    let (lock, ready) = &*worker;
                    let mut slot = lock.lock().unwrap();
                    while slot.is_none() {
                        slot = ready.wait(slot).unwrap();
                    }
                    slot.take().unwrap()
                };
                if tx.send((job.key, job.project.diagnostics())).is_err() {
                    return;
                }
                job.context.request_repaint();
            }
        });
        Self { pending, results }
    }
    pub fn submit(
        &self,
        key: (String, u64),
        project: Arc<processcraft_core::model::ProjectData>,
        context: egui::Context,
    ) {
        enqueue_latest(
            &self.pending,
            DiagnosticsJob {
                key,
                project,
                context,
            },
        );
    }
    /// Latest finished result, if any.
    pub fn poll(&self) -> Option<((String, u64), Vec<processcraft_core::Diagnostic>)> {
        self.results.try_iter().last()
    }
}

#[cfg(test)]
mod diagnostics_worker_tests {
    #[test]
    fn worker_returns_the_diagnostics_of_the_snapshot_including_conventions() {
        use processcraft_core::conventions::ConventionsProfile;
        let mut project = crate::controller::blank_project();
        project.conventions = Some(ConventionsProfile::recommended());
        let expected = project.diagnostics();
        assert!(expected.iter().any(|d| d.code.starts_with("convention")));
        let worker = super::DiagnosticsWorker::new();
        worker.submit(
            ("s".into(), 1),
            std::sync::Arc::new(project),
            egui::Context::default(),
        );
        let started = std::time::Instant::now();
        let (key, found) = loop {
            if let Some(result) = worker.poll() {
                break result;
            }
            assert!(started.elapsed().as_secs() < 10, "no worker result");
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(key, ("s".to_owned(), 1));
        assert_eq!(found, expected);
    }
}

/// Unit tests use a private recovery folder for each thread, never the desktop user's recovery
/// store: tests that run side by side would find a shared one locked.
pub(crate) fn recovery_location() -> std::path::PathBuf {
    #[cfg(test)]
    {
        struct Folder(std::path::PathBuf);
        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        thread_local! {
            static LOCATION: Folder = Folder(std::env::temp_dir().join(format!(
                "processcraft-unit-recovery-{}",
                uuid::Uuid::new_v4()
            )));
        }
        LOCATION.with(|folder| folder.0.clone())
    }
    #[cfg(not(test))]
    {
        processcraft_io::recovery::RecoveryStore::default_location()
    }
}
