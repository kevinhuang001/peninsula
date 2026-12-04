use super::*;
use serde_json::json;

#[test]
fn parses_current_opencli_envelope_and_preserves_string_order_ids() {
    let row = json!({"order_id": "1234567890123456789", "current_status": "运输中"});
    let parsed = parse_rows(json!({"ok": true, "data": [row.clone(), row]})).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].order_id, "1234567890123456789");
    assert!(parse_rows(json!({"ok": true, "data": []}))
        .unwrap()
        .is_empty());
    assert!(parse_rows(json!({"ok": false, "data": []})).is_err());
    assert!(parse_rows(json!({"data": [{}]})).is_err());
}
