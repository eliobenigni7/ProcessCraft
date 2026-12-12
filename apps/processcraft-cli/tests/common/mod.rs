//! Every headless subprocess uses an isolated profile, including XDG-aware Linux builds.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub struct Temp(pub PathBuf);

impl Temp {
    pub fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("processcraft-cli-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn command(profile: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_processcraft-cli"));
    for key in [
        "APPDATA",
        "LOCALAPPDATA",
        "USERPROFILE",
        "HOME",
        "XDG_DATA_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_STATE_HOME",
    ] {
        command.env(key, profile);
    }
    command
}
