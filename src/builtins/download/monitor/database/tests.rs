use super::*;
use rusqlite::Connection;

#[test]
fn can_read_snapshot_while_browser_has_exclusive_database_lock() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("History");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE downloads(id INTEGER); INSERT INTO downloads VALUES(42); BEGIN EXCLUSIVE;",
    )
    .unwrap();
    let count = read_with_fallback(&path, |db_path| {
        let db = Connection::open_with_flags(db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.query_row("SELECT COUNT(*) FROM downloads", [], |row| {
            row.get::<_, i64>(0)
        })
    })
    .unwrap();
    assert_eq!(count, 1);
}
