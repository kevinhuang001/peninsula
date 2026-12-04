use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DownloadState {
    Active,
    Complete,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub id: String,
    pub browser: &'static str,
    pub path: PathBuf,
    pub received: u64,
    pub bytes_per_second: f64,
    pub state: DownloadState,
}

impl Download {
    pub fn filename(&self) -> String {
        self.path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "下载文件".into())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub active: Vec<Download>,
    pub completed: Vec<Download>,
}

impl Snapshot {
    pub fn preferred_active(&self) -> Option<&Download> {
        self.active.first()
    }
}

#[cfg(test)]
mod tests;
