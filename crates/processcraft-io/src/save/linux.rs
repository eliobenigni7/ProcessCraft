//! Linux storage for ordinary local files in trusted directories. Walk each
//! directory without following links and rename relative to the pinned parent.
use super::*;
use rustix::fs::{self as unix, Mode, OFlags, RenameFlags};
use std::os::unix::fs::{MetadataExt, PermissionsExt};

fn name(path: &Path) -> io::Result<&std::ffi::OsStr> {
    path.file_name()
        .ok_or_else(|| io::Error::other("missing file name"))
}

pub(crate) fn pin_directories(path: &Path) -> io::Result<Vec<File>> {
    let parent = path
        .parent()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("missing absolute parent"))?;
    let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut pins = vec![File::from(unix::open("/", flags, Mode::empty())?)];
    for component in parent.components().skip(1) {
        let std::path::Component::Normal(part) = component else {
            return Err(io::Error::other("invalid directory component"));
        };
        let dir = unix::openat(parent_fd(&pins)?, part, flags, Mode::empty())?;
        pins.push(File::from(dir));
    }
    Ok(pins)
}

fn parent_fd(pins: &[File]) -> io::Result<&File> {
    pins.last()
        .ok_or_else(|| io::Error::other("missing directory handle"))
}

fn identity(file: &File) -> io::Result<(u64, u64)> {
    let stat = file.metadata()?;
    Ok((stat.dev(), stat.ino()))
}

pub(crate) fn verify_parent(path: &Path, pins: &[File]) -> io::Result<()> {
    let current = pin_directories(path)?;
    if identity(parent_fd(&current)?)? != identity(parent_fd(pins)?)? {
        return Err(io::Error::other("parent directory changed since grant"));
    }
    Ok(())
}

fn open(path: &Path, flags: OFlags) -> io::Result<File> {
    let dirs = pin_directories(path)?;
    let fd = unix::openat(
        parent_fd(&dirs)?,
        name(path)?,
        flags | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::RUSR | Mode::WUSR,
    )?;
    let file = File::from(fd);
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "expected a regular file with one link",
        ));
    }
    Ok(file)
}

pub(crate) fn open_target(path: &Path) -> io::Result<File> {
    open(path, OFlags::RDONLY)
}

pub(crate) fn open_lock(path: &Path) -> io::Result<File> {
    open(path, OFlags::RDWR | OFlags::CREATE)
}

pub(crate) fn same_file(a: &Path, b: &Path) -> io::Result<bool> {
    let optional = |path: &Path| match open_target(path) {
        Ok(f) => identity(&f).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    Ok(matches!((optional(a)?,optional(b)?), (Some(x),Some(y)) if x == y))
}

pub(super) fn verify_lock(path: &Path, lock: &File) -> io::Result<()> {
    let mut sidecar = path.as_os_str().to_owned();
    sidecar.push(".lock");
    if identity(lock)? != identity(&open_target(Path::new(&sidecar))?)? {
        return Err(io::Error::other("writer lock changed"));
    }
    Ok(())
}

pub(super) fn create_stage(path: &Path) -> io::Result<File> {
    open(path, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL)
}

// Do not replace someone else's file, silently lose an ACL, or grant access
// to a different group. Keep the staging file private until its content is ready.
pub(super) fn preserve_mode(stage: &File, target: &Path, exists: bool) -> io::Result<()> {
    if !exists {
        return Ok(());
    }
    let old = open_target(target)?;
    let meta = old.metadata()?;
    let mode = meta.mode() & 0o666;
    if meta.uid() != rustix::process::geteuid().as_raw()
        || mode & 0o200 == 0
        || (mode & 0o060 != 0 && meta.gid() != stage.metadata()?.gid())
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cannot safely preserve target permissions",
        ));
    }
    for file in [&old, stage] {
        match unix::fgetxattr(file, "system.posix_acl_access", &mut [0u8; 1][..]) {
            Err(rustix::io::Errno::NODATA | rustix::io::Errno::NOTSUP) => (),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "extended file ACLs are unsupported",
                ));
            }
        }
    }
    stage.set_permissions(std::fs::Permissions::from_mode(mode))
}

pub(super) fn replace(pins: &[File], stage: &Path, path: &Path, exists: bool) -> io::Result<()> {
    let parent = parent_fd(pins)?;
    let from = name(stage)?;
    let to = name(path)?;
    if exists {
        unix::renameat(parent, from, parent, to)?;
    } else {
        unix::renameat_with(parent, from, parent, to, RenameFlags::NOREPLACE)?;
    }
    Ok(())
}

pub(super) fn sync_parent(pins: &[File]) -> io::Result<()> {
    let dir = unix::openat(
        parent_fd(pins)?,
        ".",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    unix::fsync(dir)?;
    Ok(())
}

pub(super) fn discard_stage(pins: &[File], stage: &Path) -> io::Result<()> {
    unix::unlinkat(parent_fd(pins)?, name(stage)?, unix::AtFlags::empty())?;
    Ok(())
}
