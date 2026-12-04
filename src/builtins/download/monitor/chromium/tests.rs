use super::*;
#[test]
fn reads_chromium_download_states_without_modifying_the_database() {
    let path =
        std::env::temp_dir().join(format!("peninsula-chromium-{}.sqlite", std::process::id()));
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE downloads(id INTEGER,current_path TEXT,target_path TEXT,received_bytes INTEGER,state INTEGER,start_time INTEGER); INSERT INTO downloads VALUES(1,'/tmp/a.part','/tmp/a',40,0,1); INSERT INTO downloads VALUES(2,'/tmp/b','/tmp/b',100,1,2);").unwrap();
    let result = read(&path, "Chrome").unwrap();
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].state, DownloadState::Complete);
    assert_eq!(result[1].received, 40);
    db.execute_batch("BEGIN EXCLUSIVE;").unwrap();
    let locked_result = read(&path, "Chrome").unwrap();
    assert_eq!(locked_result, result);
    drop(db);
    std::fs::remove_file(path).unwrap();
}
