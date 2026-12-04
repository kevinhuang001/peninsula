use super::*;
use crate::builtins::download::monitor::{
    model::{Download, DownloadState},
    partial::{scan, CompletionTracker},
    tracker::Tracker,
};

#[test]
fn a_partial_rename_and_a_later_browser_record_only_announce_one_download() {
    let folder = tempfile::tempdir().unwrap();
    let temporary = folder.path().join("Unconfirmed 12.crdownload");
    let destination = folder.path().join("report.zip");
    fs::write(&temporary, b"report").unwrap();
    let mut partial = CompletionTracker::default();
    let dirs = HashSet::from([folder.path().to_path_buf()]);
    assert!(partial.update(&scan(&dirs)).is_empty());

    let mut browser = Tracker::default();
    assert!(browser.update("profile", &[]).is_empty());
    fs::rename(&temporary, &destination).unwrap();
    let records = partial.update(&scan(&dirs));
    let mut completed = CompletedFiles::default();
    assert_eq!(records.len(), 1);
    assert!(completed.first_completion(&records[0].path));

    // The history record uses a different name for the containing directory.
    let alias = folder.path().join("alias");
    std::os::unix::fs::symlink(folder.path(), &alias).unwrap();
    let history = Download {
        id: "history:123".into(),
        browser: "Chrome",
        path: alias.join("report.zip"),
        state: DownloadState::Complete,
        ..records[0].clone()
    };
    let history = browser.update("profile", &[history]);
    assert_eq!(history.len(), 1);
    assert!(!completed.first_completion(&history[0].path));
}

#[test]
fn replacing_the_file_at_the_same_destination_can_announce_a_new_download() {
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join("report.zip");
    let replacement = folder.path().join("another.zip");
    fs::write(&destination, b"123").unwrap();
    let mut completed = CompletedFiles::default();
    assert!(completed.first_completion(&destination));
    assert!(!completed.first_completion(&destination));

    fs::write(&replacement, b"456").unwrap();
    fs::rename(&replacement, &destination).unwrap();
    assert!(completed.first_completion(&destination));
    assert!(!completed.first_completion(&destination));
}
