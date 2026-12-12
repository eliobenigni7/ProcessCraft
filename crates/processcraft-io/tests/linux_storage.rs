//! Exercise the real Linux filesystem and kernel locks through the public save API.
#![cfg(target_os = "linux")]

use processcraft_io::{Access, FileGrant, OpenSession, SaveOutcome, SavePoint, WriterSession};
use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "Revisione à.processcraft";

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("processcraft-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn target(&self) -> PathBuf {
        self.0.join(NAME)
    }

    fn lock(&self) -> PathBuf {
        self.0.join(format!("{NAME}.lock"))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(path: &Path) -> io::Result<OpenSession> {
    WriterSession::open(&FileGrant::new(path, Access::Write)?)
}

fn writer(path: &Path) -> WriterSession {
    let OpenSession::Writable(writer) = open(path).unwrap() else {
        panic!("expected a writable session")
    };
    writer
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().mode() & 0o7777
}

#[test]
fn new_file_is_private_and_visible_only_when_complete() {
    let dir = Temp::new();
    let target = dir.target();
    let grant = FileGrant::new(&target, Access::ReadOnly).unwrap();
    assert!(matches!(
        WriterSession::open(&grant).unwrap(),
        OpenSession::ReadOnly
    ));
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    let mut session = writer(&target);
    assert_eq!(mode(&dir.lock()), 0o600);
    let result = session.save_with_hook(b"complete", |point, path| {
        if point == SavePoint::Replaced {
            assert_eq!(fs::read(path)?, b"complete");
        } else {
            assert!(!target.exists());
            assert_eq!(mode(path), 0o600);
        }
        Ok(())
    });
    assert!(
        matches!(result, SaveOutcome::Committed { warning: None }),
        "{result:?}"
    );
    assert_eq!(mode(&target), 0o600);
    assert_eq!(grant.read().unwrap(), b"complete");
    assert_eq!(grant.read_limited(8).unwrap(), b"complete");
    assert!(grant.read_limited(7).is_err());
}

#[test]
fn atomic_replacement_preserves_rw_bits_and_leaves_existing_readers_on_old_inode() {
    use std::io::Read;
    let dir = Temp::new();
    let target = dir.target();
    fs::write(&target, b"old").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o750)).unwrap();
    let mut reader = fs::File::open(&target).unwrap();
    let mut session = writer(&target);
    let result = session.save_with_hook(b"new", |point, _| {
        if point == SavePoint::Replaced {
            return Err(io::Error::other("post-commit warning"));
        }
        assert_eq!(fs::read(&target)?, b"old");
        Ok(())
    });
    assert!(
        matches!(result, SaveOutcome::Committed { warning: Some(_) }),
        "{result:?}"
    );
    assert_eq!(mode(&target), 0o640);
    assert_eq!(fs::read(&target).unwrap(), b"new");
    let mut bytes = vec![];
    reader.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"old");
    assert!(matches!(
        session.save(b"again"),
        SaveOutcome::Committed { warning: None }
    ));
}

#[test]
fn failures_before_commit_clean_stages_and_allow_retry() {
    for old in [None, Some(b"old")] {
        let dir = Temp::new();
        let target = dir.target();
        if let Some(bytes) = old {
            fs::write(&target, bytes).unwrap();
        }
        let mut session = writer(&target);
        for stop in [
            SavePoint::StageCreated,
            SavePoint::Written,
            SavePoint::Flushed,
            SavePoint::BeforeReplace,
        ] {
            let outcome = session.save_with_hook(b"new", |point, _| {
                if point == stop {
                    Err(io::Error::from(io::ErrorKind::StorageFull))
                } else {
                    Ok(())
                }
            });
            assert!(
                matches!(outcome, SaveOutcome::NotCommitted { error } if error.kind() == io::ErrorKind::StorageFull)
            );
            assert_eq!(fs::read(&target).ok().as_deref(), old.map(|b| b.as_slice()));
            assert_eq!(
                fs::read_dir(&dir.0).unwrap().count(),
                1 + usize::from(old.is_some())
            );
        }
        assert!(matches!(
            session.save(b"retry"),
            SaveOutcome::Committed { warning: None }
        ));
        assert_eq!(fs::read(target).unwrap(), b"retry");
    }
}

#[test]
fn unexpected_creation_mutation_and_incomplete_stage_are_never_committed() {
    for (has_target, change_stage) in [(false, false), (true, false), (true, true)] {
        let dir = Temp::new();
        let target = dir.target();
        if has_target {
            fs::write(&target, b"old").unwrap();
        }
        let mut session = writer(&target);
        let outcome = session.save_with_hook(b"new", |point, stage| {
            if point == SavePoint::BeforeReplace {
                fs::write(if change_stage { stage } else { &target }, b"other")?;
            }
            Ok(())
        });
        assert!(
            matches!(outcome, SaveOutcome::NotCommitted { .. }),
            "{outcome:?}"
        );
        assert_eq!(
            fs::read(&target).unwrap(),
            if change_stage {
                b"old".as_slice()
            } else {
                b"other".as_slice()
            }
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }
}

#[test]
fn read_only_targets_are_not_replaced_even_in_a_writable_directory() {
    let dir = Temp::new();
    let target = dir.target();
    fs::write(&target, b"original").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(
        FileGrant::new(&target, Access::ReadOnly)
            .unwrap()
            .read()
            .unwrap(),
        b"original"
    );
    if let Ok(OpenSession::Writable(mut session)) = open(&target) {
        assert!(matches!(
            session.save(b"new"),
            SaveOutcome::NotCommitted { .. }
        ));
    }
    assert_eq!(mode(&target), 0o444);
    assert_eq!(fs::read(target).unwrap(), b"original");
}

#[test]
fn symbolic_and_hard_links_are_refused_for_targets_and_locks() {
    for symbolic in [false, true] {
        for sidecar in [false, true] {
            let dir = Temp::new();
            let other = dir.0.join("other");
            fs::write(&other, b"original").unwrap();
            let path = if sidecar { dir.lock() } else { dir.target() };
            if symbolic {
                symlink(&other, &path).unwrap();
            } else {
                fs::hard_link(&other, &path).unwrap();
            }
            assert!(open(&dir.target()).is_err());
            if !sidecar {
                assert!(FileGrant::new(&path, Access::ReadOnly).is_err());
            }
            assert_eq!(fs::read(other).unwrap(), b"original");
        }
    }
}

#[test]
fn revalidate_parent_identity_even_when_replacement_path_has_identical_bytes() {
    let dir = Temp::new();
    let parent = dir.0.join("models");
    let moved = dir.0.join("moved");
    fs::create_dir(&parent).unwrap();
    let target = parent.join(NAME);
    fs::write(&target, b"old").unwrap();
    let mut session = writer(&target);
    fs::rename(&parent, &moved).unwrap();
    fs::create_dir(&parent).unwrap();
    fs::write(&target, b"old").unwrap();
    assert!(matches!(
        session.save(b"new"),
        SaveOutcome::NotCommitted { .. }
    ));
    assert_eq!(fs::read(&target).unwrap(), b"old");
    assert_eq!(fs::read(moved.join(NAME)).unwrap(), b"old");
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 1);
}

#[test]
fn a_symlinked_ancestor_is_refused_even_after_grant_creation() {
    let dir = Temp::new();
    let parent = dir.0.join("models");
    let other = dir.0.join("other");
    fs::create_dir(&parent).unwrap();
    fs::create_dir(&other).unwrap();
    fs::write(other.join(NAME), b"unrelated").unwrap();
    let target = parent.join(NAME);
    let grant = FileGrant::new(&target, Access::Write).unwrap();
    fs::remove_dir(&parent).unwrap();
    symlink(&other, &parent).unwrap();
    assert!(open(&target).is_err());
    assert!(grant.read().is_err());
    assert!(grant.read_limited(20).is_err());
    assert!(WriterSession::open(&grant).is_err());
    assert_eq!(fs::read_dir(other).unwrap().count(), 1);
}

#[test]
fn case_distinct_files_have_independent_locks() {
    let dir = Temp::new();
    let a = FileGrant::new(dir.0.join("Process"), Access::Write).unwrap();
    let b = FileGrant::new(dir.0.join("process"), Access::Write).unwrap();
    assert!(!a.same_target(&b).unwrap());
    let _a = writer(a.path());
    let _b = writer(b.path());
    assert!(matches!(
        WriterSession::open(&a).unwrap(),
        OpenSession::ReadOnly
    ));
}

// Spawn this test binary in a separate process to exercise actual OS lock release and
// interruption without unwinding Rust destructors.
#[test]
fn child_writer() {
    let Some(target) = std::env::var_os("PC_LINUX_STORAGE_CHILD") else {
        return;
    };
    let target = Path::new(&target);
    let mode = std::env::var("PC_LINUX_STORAGE_MODE").unwrap();
    if mode == "locked" {
        assert!(matches!(open(target).unwrap(), OpenSession::ReadOnly));
        return;
    }
    let mut session = writer(target);
    let stop = if mode == "before" {
        SavePoint::BeforeReplace
    } else {
        SavePoint::Replaced
    };
    session.save_with_hook(b"new", |point, _| {
        if point == stop {
            std::process::exit(42);
        }
        Ok(())
    });
    panic!("child never reached the requested save point");
}

#[test]
fn writer_lock_excludes_other_processes_and_is_released_on_exit() {
    let dir = Temp::new();
    let target = dir.target();
    fs::write(&target, b"old").unwrap();
    let child = |mode: &str| {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_writer"])
            .env("PC_LINUX_STORAGE_CHILD", &target)
            .env("PC_LINUX_STORAGE_MODE", mode)
            .status()
            .unwrap()
            .code()
    };
    let session = writer(&target);
    assert_eq!(child("locked"), Some(0));
    drop(session);
    assert_eq!(child("before"), Some(42));
    assert_eq!(fs::read(&target).unwrap(), b"old");
    assert_eq!(child("after"), Some(42));
    assert_eq!(fs::read(&target).unwrap(), b"new");
    let _session = writer(&target);
}

#[test]
fn parent_renamed_during_staging_cleans_only_the_pinned_directory() {
    let dir = Temp::new();
    let parent = dir.0.join("models");
    let moved = dir.0.join("moved");
    fs::create_dir(&parent).unwrap();
    let target = parent.join(NAME);
    fs::write(&target, b"old").unwrap();
    let mut session = writer(&target);
    let mut unrelated = None;
    let outcome = session.save_with_hook(b"new", |point, stage| {
        if point == SavePoint::BeforeReplace {
            fs::rename(&parent, &moved)?;
            fs::create_dir(&parent)?;
            fs::write(stage, b"unrelated file")?;
            unrelated = Some(stage.to_owned());
        }
        Ok(())
    });
    assert!(
        matches!(outcome, SaveOutcome::NotCommitted { .. }),
        "{outcome:?}"
    );
    assert_eq!(fs::read(unrelated.unwrap()).unwrap(), b"unrelated file");
    assert!(!target.exists());
    assert_eq!(fs::read(moved.join(NAME)).unwrap(), b"old");
    assert_eq!(fs::read_dir(moved).unwrap().count(), 2);
}

#[test]
fn replacing_the_sidecar_invalidates_the_first_writer() {
    let dir = Temp::new();
    let target = dir.target();
    let mut old = writer(&target);
    fs::remove_file(dir.lock()).unwrap();
    let mut active = writer(&target);
    assert!(matches!(
        old.save(b"stale lock"),
        SaveOutcome::NotCommitted { .. }
    ));
    assert!(!target.exists());
    assert!(matches!(
        active.save(b"new"),
        SaveOutcome::Committed { warning: None }
    ));
    assert_eq!(fs::read(target).unwrap(), b"new");
}
