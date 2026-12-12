//! Trust boundary for file access: a `FileGrant` is the only way this crate touches a user file.
//!
//! Grants are created by the trusted entry point (GUI dialog, CLI argument, MCP root), never from
//! document content. Creation validates the path (absolute local-disk, no UNC/device/ADS/link
//! components) and pins its ancestor directories; the read/write helpers then act only on that
//! one target.
use crate::save::platform;
use std::fs::File;
use std::io;
#[cfg(not(target_os = "linux"))]
use std::path::Prefix;
use std::path::{Component, Path, PathBuf};

/// Authority supplied by the trusted entry point, never by document content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    Write,
}

/// Capability for exactly one local file. Creating a capability writes nothing.
/// The caller is responsible for obtaining user/automation authorization first.
/// Only ordinary files in trusted directories are supported. Windows pins
/// ancestors against rename. Linux checks pinned directory identities on use.
/// These checks assume trusted directories and do not isolate hostile processes
/// running as the same user.
#[derive(Debug)]
pub struct FileGrant {
    pub(crate) canonical_path: PathBuf,
    display_path: PathBuf,
    pub(crate) access: Access,
    pub(crate) _directories: Vec<File>,
}

impl FileGrant {
    #[cfg(target_os = "linux")]
    pub(crate) fn verify_parent(&self) -> io::Result<()> {
        platform::verify_parent(&self.canonical_path, &self._directories)
    }

    /// Read only the granted file, subject to the native archive size limit.
    pub fn read(&self) -> io::Result<Vec<u8>> {
        #[cfg(target_os = "linux")]
        self.verify_parent()?;
        crate::save::read_target(&self.canonical_path)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "granted file missing"))
    }

    /// Read at most `max` bytes from the opened file, rejecting larger streams.
    pub fn read_limited(&self, max: usize) -> io::Result<Vec<u8>> {
        use std::io::Read;
        #[cfg(target_os = "linux")]
        self.verify_parent()?;
        let mut file = platform::open_target(&self.canonical_path)?;
        let mut bytes = Vec::new();
        (&mut file)
            .take((max as u64).saturating_add(1))
            .read_to_end(&mut bytes)?;
        if bytes.len() > max {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "file exceeds limit",
            ));
        }
        Ok(bytes)
    }

    /// Compare existing files by identity and new destinations by platform path semantics.
    pub fn same_target(&self, other: &Self) -> io::Result<bool> {
        #[cfg(target_os = "linux")]
        {
            self.verify_parent()?;
            other.verify_parent()?;
            if self.canonical_path == other.canonical_path {
                return Ok(true);
            }
        }
        #[cfg(not(target_os = "linux"))]
        if self
            .canonical_path
            .to_string_lossy()
            .eq_ignore_ascii_case(&other.canonical_path.to_string_lossy())
        {
            return Ok(true);
        }
        platform::same_file(&self.canonical_path, &other.canonical_path)
    }
    pub fn path(&self) -> &Path {
        &self.display_path
    }

    pub fn new(path: impl AsRef<Path>, access: Access) -> io::Result<Self> {
        let path = path.as_ref();
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "absolute file path required",
            ));
        }
        #[cfg(target_os = "linux")]
        let canonical = linux_path(path)?;
        // Reject UNC/device paths, ADS, dot traversal, and all link-bearing paths.
        #[cfg(not(target_os = "linux"))]
        for (index, component) in path.components().enumerate() {
            match component {
                Component::Prefix(prefix)
                    if index == 0 && matches!(prefix.kind(), Prefix::Disk(_)) => {}
                Component::RootDir => {}
                Component::Normal(name) if valid_name(name) => {}
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "unsupported grant path",
                    ));
                }
            }
        }
        let directories = platform::pin_directories(path)?;
        #[cfg(target_os = "linux")]
        {
            // Validate existing targets. Absence is allowed until a read or a
            // save, as for the other supported platform. Never follow a link
            // to get a "canonical" path for a new file.
            match platform::open_target(&canonical) {
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            platform::verify_parent(&canonical, &directories)?;
        }
        // Validate before canonicalizing, so canonicalization cannot hide a
        // followed reparse point. Unify NTFS case/8.3 aliases for sidecar naming.
        #[cfg(not(target_os = "linux"))]
        let canonical = match platform::open_target(path) {
            Ok(file) => platform::canonical_file(&file)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => std::fs::canonicalize(
                path.parent()
                    .ok_or_else(|| io::Error::other("missing parent"))?,
            )?
            .join(
                path.file_name()
                    .ok_or_else(|| io::Error::other("missing name"))?,
            ),
            Err(error) => return Err(error),
        };
        Ok(Self {
            canonical_path: canonical,
            display_path: path.to_path_buf(),
            access,
            _directories: directories,
        })
    }
}

/// Normalize redundant separators and internal "." components without
/// resolving symlinks or converting non-UTF-8 names to replacement characters.
#[cfg(target_os = "linux")]
fn linux_path(path: &Path) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = path.as_os_str().as_bytes();
    if bytes.contains(&0)
        || bytes.ends_with(b"/")
        || bytes.ends_with(b"/.")
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unsupported grant path",
        ));
    }
    Ok(path.components().collect())
}

#[cfg(not(target_os = "linux"))]
fn valid_name(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    if name.ends_with([' ', '.']) || name.chars().any(|c| c < ' ' || "<>:\"/\\|?*".contains(c)) {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "COM¹" | "COM²" | "COM³" | "LPT¹" | "LPT²" | "LPT³"
    ) && !(stem.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}
