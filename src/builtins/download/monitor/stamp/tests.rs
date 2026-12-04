use super::*;
#[test]
fn changes_when_database_or_its_wal_changes() {
    let folder = tempfile::tempdir().unwrap();
    let db = folder.path().join("History");
    fs::write(&db, b"old").unwrap();
    let before = capture(&db);
    fs::write(folder.path().join("History-wal"), b"transaction").unwrap();
    assert_ne!(capture(&db), before);
}
