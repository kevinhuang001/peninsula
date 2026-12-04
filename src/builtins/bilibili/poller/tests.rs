use super::parse_counts;
use serde_json::json;

#[test]
fn parses_plugin_rows_and_defaults_missing_optional_categories_to_zero() {
    let counts = parse_counts(&json!({
        "ok": true,
        "data": [
            {"category": "回复我的", "count": 3, "source": "msgfeed.reply"},
            {"category": "我的消息", "count": "2", "source": "single_unread.follow_unread"}
        ]
    }))
    .unwrap();
    assert_eq!(counts["回复我的"], 3);
    assert_eq!(counts["我的消息"], 2);
    assert_eq!(counts["群消息"], 0);
    assert_eq!(counts["收到的赞"], 0);
}

#[test]
fn parses_plugin_rows_inside_the_opencli_data_envelope() {
    let counts =
        parse_counts(&json!({"data": {"data": [{"category": "@我的", "count": 1}]}})).unwrap();
    assert_eq!(counts["@我的"], 1);
}
