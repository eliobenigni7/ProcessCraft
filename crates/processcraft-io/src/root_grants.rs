//! Roots explicitly authorized by a trusted entry point, not by client requests.
use crate::{Access, FileGrant};
use std::{
    io,
    path::{Path, PathBuf},
};

/// Keeps directory handles alive for the lifetime of the authorization.
#[derive(Debug)]
pub struct RootGrant {
    root: PathBuf,
    access: Access,
    _pin: FileGrant,
}

impl RootGrant {
    pub fn new(root: impl AsRef<Path>, access: Access) -> io::Result<Self> {
        let root = root.as_ref();
        if !root.is_absolute() || !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "absolute existing directory required",
            ));
        }
        // FileGrant validates and pins every ancestor, including the root itself.
        let pin = FileGrant::new(
            root.join("processcraft-root-grant-sentinel"),
            Access::ReadOnly,
        )?;
        #[cfg(target_os = "linux")]
        let canonical = pin
            .canonical_path
            .parent()
            .ok_or_else(|| io::Error::other("missing root"))?
            .to_owned();
        #[cfg(not(target_os = "linux"))]
        let canonical = std::fs::canonicalize(root)?;
        Ok(Self {
            root: canonical,
            access,
            _pin: pin,
        })
    }

    pub fn grant(&self, path: impl AsRef<Path>, access: Access) -> io::Result<FileGrant> {
        if access == Access::Write && self.access != Access::Write {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "read-only root",
            ));
        }
        let path = path.as_ref();
        #[cfg(target_os = "linux")]
        {
            // Reject siblings before probing the target. Linux roots retain
            // their original identity even when a directory is renamed.
            if !path.starts_with(&self.root) || path == self.root {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "path outside authorized root",
                ));
            }
            self._pin.verify_parent()?;
        }
        let grant = FileGrant::new(path, access)?;
        #[cfg(target_os = "linux")]
        self._pin.verify_parent()?;
        if !grant.canonical_path.starts_with(&self.root) || grant.canonical_path == self.root {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "path outside authorized root",
            ));
        }
        Ok(grant)
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;
    #[test]
    fn only_files_within_explicit_root_are_granted() {
        let base =
            std::env::temp_dir().join(format!("processcraft-root-test-{}", uuid::Uuid::new_v4()));
        let allowed = base.join("allowed");
        let sibling = base.join("allowed-other");
        std::fs::create_dir_all(&allowed).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();
        let root = RootGrant::new(&allowed, Access::ReadOnly).unwrap();
        assert!(root.grant(allowed.join("ok.txt"), Access::ReadOnly).is_ok());
        assert!(root.grant(allowed.join("ok.txt"), Access::Write).is_err());
        assert!(
            root.grant(sibling.join("escape.txt"), Access::ReadOnly)
                .is_err()
        );
        assert!(
            root.grant(
                allowed.join("..").join("allowed-other").join("escape.txt"),
                Access::ReadOnly
            )
            .is_err()
        );
        drop(root);
        std::fs::remove_dir_all(base).unwrap();
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use super::*;
    use std::{
        ffi::OsStr,
        fs,
        os::unix::{ffi::OsStrExt, fs::symlink},
    };

    struct Tree(PathBuf);
    impl Tree {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("pc-grants-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn exact_names_and_nonexistent_destinations_are_preserved() {
        let tree = Tree::new();
        let base = tree.0.join("Cartella üñí 字");
        fs::create_dir(&base).unwrap();
        let root = RootGrant::new(&base, Access::Write).unwrap();
        let input = base.join("CON:pràtica.BPMN");
        let output = base.join("CON:pràtica.bpmn");
        fs::write(&input, b"abcd").unwrap();
        let source = root.grant(&input, Access::ReadOnly).unwrap();
        let destination = root.grant(&output, Access::Write).unwrap();
        assert_eq!(destination.path(), output);
        assert!(!output.exists());
        assert!(!source.same_target(&destination).unwrap());
        assert!(!destination.same_target(&source).unwrap());
        let alias = root
            .grant(base.join("./CON:pràtica.bpmn"), Access::Write)
            .unwrap();
        assert!(destination.same_target(&alias).unwrap());
        fs::write(&output, b"new").unwrap();
        assert!(!source.same_target(&destination).unwrap());
        assert_eq!(source.read_limited(4).unwrap(), b"abcd");
        assert_eq!(
            source.read_limited(3).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(destination.read().unwrap(), b"new");

        // Invalid UTF-8 bytes must not collapse to the same replacement character.
        let first = root
            .grant(base.join(OsStr::from_bytes(b"one-\xff")), Access::Write)
            .unwrap();
        let second = root
            .grant(base.join(OsStr::from_bytes(b"one-\xfe")), Access::Write)
            .unwrap();
        assert!(!first.same_target(&second).unwrap());
        assert!(root.grant(base.join("missing/new"), Access::Write).is_err());
        assert!(root.grant(base.join("bad\0name"), Access::Write).is_err());
        assert!(root.grant(base.join("file/."), Access::Write).is_err());
        assert!(root.grant(base.join("file/"), Access::Write).is_err());
        assert!(root.grant("relative", Access::ReadOnly).is_err());
    }

    #[test]
    fn roots_reject_symlinks_and_case_siblings() {
        let tree = Tree::new();
        let base = tree.0.join("Work");
        let outside = tree.0.join("work");
        fs::create_dir(&base).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("file"), b"outside").unwrap();
        let root = RootGrant::new(&base, Access::Write).unwrap();
        symlink(&outside, base.join("alias")).unwrap();
        symlink(outside.join("file"), base.join("link")).unwrap();
        symlink(outside.join("missing"), base.join("dangling")).unwrap();
        assert!(RootGrant::new(base.join("alias"), Access::ReadOnly).is_err());
        assert!(root.grant(outside.join("file"), Access::ReadOnly).is_err());
        for path in [
            "alias/file",
            "alias/new",
            "link",
            "dangling",
            "../work/file",
            "alias",
        ] {
            assert!(
                root.grant(base.join(path), Access::Write).is_err(),
                "{path}"
            );
        }
        let future = root.grant(base.join("future"), Access::Write).unwrap();
        symlink(outside.join("file"), base.join("future")).unwrap();
        assert!(future.read().is_err());
        assert!(future.read_limited(12).is_err());
    }

    #[test]
    fn replacing_authorized_root_invalidates_existing_and_future_grants() {
        let tree = Tree::new();
        let base = tree.0.join("authorized");
        fs::create_dir(&base).unwrap();
        fs::write(base.join("input"), b"original").unwrap();
        let root = RootGrant::new(&base, Access::Write).unwrap();
        let input = root.grant(base.join("input"), Access::ReadOnly).unwrap();
        fs::rename(&base, tree.0.join("moved")).unwrap();
        fs::create_dir(&base).unwrap();
        fs::write(base.join("input"), b"replacement").unwrap();
        assert!(input.read().is_err());
        assert!(input.read_limited(32).is_err());
        assert!(input.same_target(&input).is_err());
        assert!(root.grant(base.join("input"), Access::ReadOnly).is_err());
        assert!(root.grant(base.join("new"), Access::Write).is_err());
    }
}
