//! A diagram overview with its own fixed scale, independent of the canvas zoom and pan.
use super::{Gesture, Pos2, ProcessCraft, Rect, Sense, Vec2, diagram_extents, to_model, to_screen};
use egui::{Key, Stroke, StrokeKind};
use processcraft_core::model::Diagram;

struct Projection {
    rect: Rect,
    origin: (f64, f64),
    scale: f32,
}

impl Projection {
    fn new((x, y, right, bottom): (f64, f64, f64, f64), area: Rect) -> Self {
        let size = Vec2::new((right - x).max(1.0) as f32, (bottom - y).max(1.0) as f32);
        let scale = (area.width() / size.x).min(area.height() / size.y);
        Self {
            rect: Rect::from_center_size(area.center(), size * scale),
            origin: (x, y),
            scale,
        }
    }

    fn point(&self, x: f64, y: f64) -> Pos2 {
        self.rect.min
            + Vec2::new((x - self.origin.0) as f32, (y - self.origin.1) as f32) * self.scale
    }

    fn camera_at(&self, pos: Pos2, viewport: Vec2) -> (f64, f64) {
        let (x, y) = to_model(self.rect, self.origin, self.scale, self.rect.clamp(pos));
        (
            x - f64::from(viewport.x) / 2.0,
            y - f64::from(viewport.y) / 2.0,
        )
    }
}

impl ProcessCraft {
    pub(in crate::app) fn minimap_ui(
        &mut self,
        ctx: &egui::Context,
        canvas: Rect,
        bottom: f32,
        diagram: &Diagram,
    ) {
        // Keep clear of the editing tools and the overlay legend, and expose drop targets.
        let top = canvas.top() + if self.multi.len() >= 2 { 64.0 } else { 12.0 };
        let width = (canvas.width() * 0.32).min(192.0);
        let height = (width * 0.6).min(bottom - top - 20.0);
        if width < 100.0
            || height < 60.0
            || self.canvas.palette_drag.is_some()
            || self.drag.is_some()
            || !matches!(self.canvas.gesture, None | Some(Gesture::Pan))
            || self.canvas.label_edit.is_some()
        {
            return;
        }
        let Some(extents) = diagram_extents(diagram) else {
            return;
        };
        let theme = self.theme;
        egui::Area::new(egui::Id::unique("processcraft-minimap"))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(Pos2::new(canvas.right() - 12.0, top))
            .show(ctx, |ui| {
                crate::app::overlays::capsule_frame(theme).show(ui, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
                    let label = "Minimap. Click or drag to pan, or focus and use the arrow keys.";
                    response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, label));
                    let response = response
                        .on_hover_cursor(egui::CursorIcon::Crosshair)
                        .on_hover_text(label);
                    let map = Projection::new(extents, rect.shrink(6.0));
                    let viewport = canvas.size() / self.zoom;
                    self.navigate_minimap(ui, &response, &map, viewport);
                    self.paint_minimap(ui, &response, &map, viewport, diagram);
                });
            });
    }
    fn navigate_minimap(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        map: &Projection,
        viewport: Vec2,
    ) {
        let old_camera = self.camera;
        if response.clicked()
            || response.dragged_by(egui::PointerButton::Primary)
            || response.drag_stopped_by(egui::PointerButton::Primary)
        {
            let pos = response
                .interact_pointer_pos()
                .unwrap_or(response.rect.center());
            self.camera = map.camera_at(pos, viewport);
        }
        if response.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            ui.input(|i| {
                let steps = |a, b| i.num_presses(a) as f64 - i.num_presses(b) as f64;
                self.camera.0 +=
                    steps(Key::ArrowRight, Key::ArrowLeft) * f64::from(viewport.x) / 4.0;
                self.camera.1 += steps(Key::ArrowDown, Key::ArrowUp) * f64::from(viewport.y) / 4.0;
            });
        }
        if self.camera != old_camera {
            ui.ctx().request_repaint();
        }
    }
    fn paint_minimap(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        map: &Projection,
        viewport: Vec2,
        diagram: &Diagram,
    ) {
        let p = self.theme.palette();
        let rect = response.rect;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6, p.canvas);
        for edge in &diagram.edges {
            let color = if self.selected.as_ref() == Some(&edge.element) {
                p.selection
            } else {
                p.faint
            };
            for segment in edge.waypoints.windows(2) {
                let [a, b] = [&segment[0], &segment[1]];
                painter.line_segment(
                    [map.point(a.x, a.y), map.point(b.x, b.y)],
                    Stroke::new(1.0, color),
                );
            }
        }
        for shape in &diagram.shapes {
            let r = to_screen(map.rect, map.origin, map.scale, &shape.bounds);
            let color = if self.selected.as_ref() == Some(&shape.element) {
                p.selection
            } else {
                p.muted
            };
            if r.width().min(r.height()) < 4.0 {
                painter.rect_filled(
                    Rect::from_center_size(r.center(), r.size().max(Vec2::splat(1.5))),
                    1,
                    color,
                );
            } else {
                painter.rect_stroke(r, 1, Stroke::new(1.2, color), StrokeKind::Inside);
            }
        }
        let view = Rect::from_min_size(
            map.point(self.camera.0, self.camera.1),
            viewport * map.scale,
        )
        .intersect(rect.shrink(2.0));
        if view.is_positive() {
            painter.rect_filled(view, 2, p.accent.gamma_multiply(0.16));
            painter.rect_stroke(view, 2, Stroke::new(1.5, p.accent_ink), StrokeKind::Inside);
        }
        if response.has_focus() {
            painter.rect_stroke(rect, 6, Stroke::new(1.5, p.selection), StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::NodeKind;

    #[test]
    fn projection_keeps_aspect_ratio_and_round_trips_negative_coordinates() {
        let area = Rect::from_min_size(Pos2::new(720.0, 20.0), Vec2::new(160.0, 90.0));
        let map = Projection::new((-1000.0, -300.0, 3000.0, 100.0), area);
        assert_eq!(map.rect.center(), area.center());
        assert_eq!(map.rect.size(), Vec2::new(160.0, 16.0));
        let view = Vec2::new(400.0, 240.0);
        let camera = map.camera_at(map.point(-500.0, -200.0), view);
        assert!((camera.0 + 700.0).abs() < 0.001);
        assert!((camera.1 + 320.0).abs() < 0.001);
        assert_eq!(map.camera_at(Pos2::ZERO, view), (-1200.0, -420.0));
    }

    #[test]
    fn focused_minimap_arrows_pan_instead_of_moving_selection() {
        let mut app = ProcessCraft::default();
        app.add(NodeKind::Task);
        let before = app.ctl.session.snapshot();
        let ctx = egui::Context::default();
        let camera = app.camera;
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(100.0), Sense::click_and_drag());
                    response.request_focus();
                    app.canvas_shortcuts(ui.ctx());
                    let map = Projection::new((0.0, 0.0, 500.0, 500.0), rect);
                    app.navigate_minimap(ui, &response, &map, Vec2::new(400.0, 200.0));
                },
            );
            output.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![egui::Event::Key {
            key: Key::ArrowUp,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert_eq!(app.camera, (camera.0, camera.1 - 50.0));
        assert_eq!(app.ctl.session.snapshot().generation, before.generation);
    }

    #[test]
    fn minimap_click_and_drag_move_the_camera_only() {
        let mut app = ProcessCraft::default();
        app.add(NodeKind::Task);
        app.canvas.minimap = true;
        let before = app.ctl.session.snapshot();
        let selection = app.selected.clone();
        let ctx = egui::Context::default();
        let frame = |app: &mut ProcessCraft, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 600.0))),
                    events,
                    ..Default::default()
                },
                |ui| app.canvas_ui(ui),
            );
            output.textures_delta.clear();
        };
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        let rect = ctx
            .memory(|m| m.area_rect(egui::Id::unique("processcraft-minimap")))
            .unwrap();
        let left = rect.center() - Vec2::new(35.0, 0.0);
        let right = rect.center() + Vec2::new(35.0, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let zoom = app.zoom;
        app.camera = (-10000.0, -10000.0);
        frame(&mut app, vec![egui::Event::PointerMoved(left)]);
        frame(&mut app, vec![button(left, true)]);
        frame(&mut app, vec![button(left, false)]);
        let start = app.camera;
        assert!(start.0 > -10000.0);
        frame(&mut app, vec![button(left, true)]);
        frame(&mut app, vec![egui::Event::PointerMoved(right)]);
        frame(&mut app, vec![button(right, false)]);
        assert!(app.camera.0 > start.0);
        assert_eq!(app.zoom, zoom);
        assert_eq!(app.selected, selection);
        let after = app.ctl.session.snapshot();
        assert_eq!(after.generation, before.generation);
        assert_eq!(after.dirty, before.dirty);
        assert_eq!(after.undo_count, before.undo_count);
    }
}
