use super::{AreaKind, StorageArea};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct Value {
    count: u32,
}

#[test]
fn json_round_trip_is_atomic_and_corrupt_files_are_retained() {
    let root = tempfile::tempdir().unwrap();
    let area = StorageArea::new(AreaKind::Data, root.path().into());
    area.write_json("nested/value.json", &Value { count: 7 })
        .unwrap();
    assert_eq!(
        area.read_json::<Value>("nested/value.json").unwrap(),
        Some(Value { count: 7 })
    );
    std::fs::write(root.path().join("broken.json"), b"{").unwrap();
    assert!(area.read_json::<Value>("broken.json").is_err());
    assert_eq!(
        std::fs::read(root.path().join("broken.json")).unwrap(),
        b"{"
    );
}

#[test]
fn paths_cannot_escape_the_extension_area() {
    let area = StorageArea::new(AreaKind::Data, "unused".into());
    assert!(area.path("../outside").is_err());
    assert!(area.path("/outside").is_err());
    assert!(area.path("nested/value.json").is_ok());
}
