use super::*;
#[cfg(unix)]
#[test]
fn completed_rename_is_detected_even_when_browser_does_not_record_history() {
    let folder = tempfile::tempdir().unwrap();
    let temporary = folder.path().join("Unconfirmed 123.crdownload");
    let final_path = folder.path().join("real-name.zip");
    fs::write(&temporary, b"download").unwrap();
    let directories = HashSet::from([folder.path().to_path_buf()]);
    let mut tracker = CompletionTracker::default();
    assert!(tracker.update(&scan(&directories)).is_empty());
    fs::rename(temporary, &final_path).unwrap();
    let complete = tracker.update(&scan(&directories));
    assert_eq!(complete.len(), 1);
    assert_eq!(complete[0].path, final_path);
    assert!(tracker.update(&[]).is_empty());
}

#[cfg(unix)]
#[test]
fn cancelling_a_partial_does_not_count_an_older_file_at_the_same_path() {
    let folder = tempfile::tempdir().unwrap();
    let temporary = folder.path().join("report.zip.crdownload");
    fs::write(folder.path().join("report.zip"), b"old").unwrap();
    fs::write(&temporary, b"partial").unwrap();
    let dirs = HashSet::from([folder.path().to_path_buf()]);
    let mut tracker = CompletionTracker::default();
    tracker.update(&scan(&dirs));

    fs::remove_file(temporary).unwrap();
    assert!(tracker.update(&scan(&dirs)).is_empty());
}

#[test]
fn detects_live_chromium_partial_file_amount() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("report.zip.crdownload"), vec![0; 42]).unwrap();
    fs::write(folder.path().join("unrelated.txt"), b"hello").unwrap();
    let downloads = scan(&HashSet::from([folder.path().to_path_buf()]));
    assert_eq!(downloads.len(), 1);
    assert_eq!(downloads[0].path, folder.path().join("report.zip"));
    assert_eq!(downloads[0].received, 42);
}
