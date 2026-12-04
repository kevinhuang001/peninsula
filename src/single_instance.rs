//! A per-user OS file lock, held for the entire application lifetime.
//! Keep the file in place: deleting it would allow a second inode to be locked.
use std::{
    env,
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::{Path, PathBuf},
};

pub(crate) struct InstanceGuard {
    _file: File,
}

impl InstanceGuard {
    pub(crate) fn acquire() -> io::Result<Option<Self>> {
        Self::acquire_at(&instance_path()?)
    }

    fn acquire_at(path: &Path) -> io::Result<Option<Self>> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

fn instance_path() -> io::Result<PathBuf> {
    let root = if cfg!(target_os = "windows") {
        env::var_os("LOCALAPPDATA")
            .or_else(|| env::var_os("APPDATA"))
            .map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
    }
    .ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "user state directory is unavailable",
        )
    })?;
    Ok(root.join("island-lab").join("instance.lock"))
}

#[cfg(test)]
mod tests;
