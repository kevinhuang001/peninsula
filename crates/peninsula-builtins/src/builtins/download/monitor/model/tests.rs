use super::{Download, DownloadState, Snapshot};
use std::path::PathBuf;

fn active(id: &str) -> Download {
    Download {
        id: id.into(),
        browser: "Chrome",
        path: PathBuf::from(format!("/tmp/{id}")),
        received: 100,
        bytes_per_second: 1.0,
        state: DownloadState::Active,
    }
}

#[test]
fn capsule_download_uses_the_first_active_download() {
    let snapshot = Snapshot {
        active: vec![active("partial"), active("browser-row")],
        completed: Vec::new(),
    };
    assert_eq!(snapshot.preferred_active().unwrap().id, "partial");
}

#[test]
fn capsule_download_returns_none_when_nothing_is_active() {
    let _snapshot = Snapshot {
        active: vec![active("partial")],
        completed: Vec::new(),
    };
    assert!(Snapshot::default().preferred_active().is_none());
}
