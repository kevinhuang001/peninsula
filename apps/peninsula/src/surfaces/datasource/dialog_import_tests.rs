use super::*;

#[test]
fn picker_rejects_bad_extensions_and_malformed_json() {
    let dir = tempfile::tempdir().unwrap();
    let wrong = dir.path().join("anything.txt");
    fs::write(&wrong, "{}").unwrap();
    assert!(read_definition_file(&wrong)
        .unwrap_err()
        .contains(".pds.json"));
    let invalid = dir.path().join("broken.pds.json");
    fs::write(&invalid, "{").unwrap();
    assert!(read_definition_file(&invalid)
        .unwrap_err()
        .contains("Schema"));
}
