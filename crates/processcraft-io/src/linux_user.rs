//! Linux user data roots. Open each directory relative to its verified parent.
//! Newly created components are private from the instant they become visible.
use rustix::{
    fs::{self, AtFlags, Mode, OFlags},
    io::Errno,
    process::geteuid,
};
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

fn xdg_path(xdg: Option<PathBuf>, home: Option<PathBuf>, fallback: &str, leaf: &str) -> PathBuf {
    xdg.filter(|path| path.is_absolute())
        .or_else(|| {
            home.filter(|path| path.is_absolute())
                .map(|home| home.join(fallback))
        })
        .map(|base| base.join("processcraft").join(leaf))
        // No absolute base available. An empty path fails closed at both callers.
        .unwrap_or_default()
}

pub(crate) fn settings_path() -> PathBuf {
    xdg_path(
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        std::env::home_dir(),
        ".config",
        "settings.json",
    )
}

pub(crate) fn recovery_path() -> PathBuf {
    xdg_path(
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        std::env::home_dir(),
        ".local/state",
        "recovery",
    )
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "expected a private, user-owned directory (0700) under trusted parents",
    )
}

pub(crate) fn create_or_verify(path: &Path) -> io::Result<File> {
    if !path.is_absolute() || path.file_name().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "absolute user directory required",
        ));
    }
    let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut dir = File::from(fs::open("/", flags, Mode::empty())?);
    let uid = geteuid().as_raw();
    let mut parts = path.components().skip(1).peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return Err(denied());
        };
        let open = || fs::openat(&dir, name, flags, Mode::empty());
        let next = match open() {
            Err(Errno::NOENT) => {
                match fs::mkdirat(&dir, name, Mode::RWXU) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(error) => return Err(error.into()),
                }
                open()?
            }
            result => result?,
        };
        dir = File::from(next);
        let stat = dir.metadata()?;
        // A sticky directory such as /tmp protects its users' child names.
        if (stat.uid() != uid && stat.uid() != 0)
            || (stat.mode() & 0o022 != 0 && stat.mode() & 0o1000 == 0)
            || (parts.peek().is_none() && (stat.uid() != uid || stat.mode() & 0o777 != 0o700))
        {
            return Err(denied());
        }
    }
    Ok(dir)
}

fn settings_target(path: &Path) -> io::Result<(File, &OsStr)> {
    let name = path.file_name().ok_or_else(denied)?;
    let dir = create_or_verify(path.parent().ok_or_else(denied)?)?;
    Ok((dir, name))
}

pub(crate) fn read_settings(path: &Path) -> io::Result<Vec<u8>> {
    let (dir, name) = settings_target(path)?;
    let file = File::from(fs::openat(
        &dir,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )?);
    let stat = file.metadata()?;
    if !stat.is_file() || stat.uid() != geteuid().as_raw() || stat.nlink() != 1 {
        return Err(denied());
    }
    const LIMIT: u64 = 1024 * 1024;
    let mut bytes = vec![];
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "settings too large",
        ));
    }
    Ok(bytes)
}

pub(crate) fn write_settings(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (dir, name) = settings_target(path)?;
    let tmp = format!(".settings-{}.tmp", uuid::Uuid::new_v4());
    let mut file = File::from(fs::openat(
        &dir,
        tmp.as_str(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )?);
    let result = file
        .write_all(bytes)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::renameat(&dir, tmp.as_str(), &dir, name).map_err(Into::into));
    if result.is_err() {
        let _ = fs::unlinkat(&dir, tmp.as_str(), AtFlags::empty());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    fn test_directory() -> PathBuf {
        std::env::temp_dir().join(format!("pc-linux-user-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn only_absolute_xdg_paths_override_the_home_fallback() {
        let path = |xdg: &str| {
            xdg_path(
                Some(xdg.into()),
                Some("/home/user".into()),
                ".config",
                "settings.json",
            )
        };
        assert_eq!(
            path("/data/配置"),
            Path::new("/data/配置/processcraft/settings.json")
        );
        for xdg in ["", "relative"] {
            assert_eq!(
                path(xdg),
                Path::new("/home/user/.config/processcraft/settings.json")
            );
        }
        assert_eq!(
            xdg_path(None, Some("/home/user".into()), ".local/state", "recovery"),
            Path::new("/home/user/.local/state/processcraft/recovery")
        );
        assert!(
            xdg_path(None, None, ".config", "settings.json")
                .as_os_str()
                .is_empty()
        );
    }

    #[test]
    fn private_creation_rejects_directory_links_and_shared_parents() {
        let root = test_directory();
        let private = root.join("state");
        create_or_verify(&private).unwrap();
        for path in [&root, &private] {
            assert_eq!(fs::metadata(path).unwrap().mode() & 0o777, 0o700);
        }
        symlink(&private, root.join("link")).unwrap();
        assert!(create_or_verify(&root.join("link")).is_err());
        assert!(create_or_verify(&root.join("link/child")).is_err());
        assert!(!private.join("child").exists());
        fs::set_permissions(&private, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(create_or_verify(&private.join("child")).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn settings_ignore_links_and_replace_without_following_them() {
        let root = test_directory();
        create_or_verify(&root).unwrap();
        let other = root.join("other");
        let settings = root.join("settings.json");
        fs::write(&other, b"unchanged").unwrap();
        symlink(&other, &settings).unwrap();
        assert!(read_settings(&settings).is_err());
        write_settings(&settings, b"{}").unwrap();
        assert_eq!(read_settings(&settings).unwrap(), b"{}");
        assert_eq!(fs::metadata(&settings).unwrap().mode() & 0o777, 0o600);
        assert_eq!(fs::read(&other).unwrap(), b"unchanged");
        fs::remove_dir_all(root).unwrap();
    }
}
