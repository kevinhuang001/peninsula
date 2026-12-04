use super::*;
#[test]
fn parses_safari_downloads_and_partial_size() {
    let folder = tempfile::tempdir().unwrap();
    let target = folder.path().join("report.zip");
    fs::write(folder.path().join("report.zip.download"), vec![0; 40]).unwrap();
    let mut item = plist::Dictionary::new();
    item.insert(
        "DownloadEntryPath".into(),
        plist::Value::String(target.to_string_lossy().into()),
    );
    item.insert(
        "DownloadEntryIdentifier".into(),
        plist::Value::String("abc".into()),
    );
    let mut root = plist::Dictionary::new();
    root.insert(
        "DownloadHistory".into(),
        plist::Value::Array(vec![plist::Value::Dictionary(item)]),
    );
    let path = folder.path().join("Downloads.plist");
    plist::Value::Dictionary(root).to_file_xml(&path).unwrap();
    let items = read(&path).unwrap();
    assert_eq!(items[0].state, DownloadState::Active);
    assert_eq!(items[0].received, 40);
}
