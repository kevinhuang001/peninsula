use std::{
    collections::HashSet,
    fs::{self, Metadata},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Default)]
pub(super) struct CompletedFiles(HashSet<CompletedFile>);

#[derive(Eq, Hash, PartialEq)]
enum CompletedFile {
    Identified {
        identity: (u64, u64),
        created: Option<SystemTime>,
    },
    Path {
        path: PathBuf,
        created: Option<SystemTime>,
        modified: Option<SystemTime>,
        len: u64,
    },
}

impl CompletedFiles {
    pub fn first_completion(&mut self, path: &Path) -> bool {
        let Ok(metadata) = fs::metadata(path) else {
            return false;
        };
        if !metadata.is_file() {
            return false;
        }

        // Browser history and the temporary-file watcher can report the same
        // finished file under different paths or many polls apart.
        let key = if let Some(identity) = file_identity(&metadata) {
            CompletedFile::Identified {
                identity,
                created: metadata.created().or_else(|_| metadata.modified()).ok(),
            }
        } else {
            CompletedFile::Path {
                path: path.canonicalize().unwrap_or_else(|_| path.to_path_buf()),
                created: metadata.created().ok(),
                modified: metadata.modified().ok(),
                len: metadata.len(),
            }
        };
        self.0.insert(key)
    }
}

#[cfg(unix)]
pub(super) fn file_identity(metadata: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
pub(super) fn file_identity(_metadata: &Metadata) -> Option<(u64, u64)> {
    None
}

#[cfg(all(test, unix))]
mod tests;
