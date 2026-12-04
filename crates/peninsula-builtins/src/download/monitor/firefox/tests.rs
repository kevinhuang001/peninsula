use super::*;
#[test]
fn parses_firefox_in_progress_store_current_download_amount() {
    let path = std::env::temp_dir().join(format!("peninsula-firefox-{}.json", std::process::id()));
    fs::write(&path, r#"{"list":[{"target":{"path":"/tmp/report.pdf"},"currentBytes":50,"startTime":"2026-11-16T00:00:00Z"}]}"#).unwrap();
    let list = read_store(&path);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].received, 50);
    assert_eq!(list[0].state, DownloadState::Active);
    fs::remove_file(path).unwrap();
}

#[test]
fn reads_firefox_download_annotations_as_completed_files() {
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("places.sqlite");
    let target = folder.path().join("文件.pdf");
    let uri = url::Url::from_file_path(&target).unwrap().to_string();
    let db = Connection::open(&database).unwrap();
    db.execute_batch("CREATE TABLE moz_anno_attributes(id INTEGER,name TEXT); CREATE TABLE moz_annos(place_id INTEGER,anno_attribute_id INTEGER,content TEXT,lastModified INTEGER); INSERT INTO moz_anno_attributes VALUES(1,'downloads/destinationFileURI'),(2,'downloads/metaData');").unwrap();
    db.execute("INSERT INTO moz_annos VALUES(10,1,?1,42)", [&uri])
        .unwrap();
    db.execute(
        "INSERT INTO moz_annos VALUES(10,2,?1,42)",
        [r#"{"state":1}"#],
    )
    .unwrap();
    let items = read(&database).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].path, target);
    assert_eq!(items[0].state, DownloadState::Complete);
    assert_eq!(items[0].received, 0);
}
