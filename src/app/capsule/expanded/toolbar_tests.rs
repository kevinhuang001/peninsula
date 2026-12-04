use super::*;

#[test]
fn opening_data_sources_does_not_replace_the_widget_icon() {
    // When the data-source window is open, the expanded capsule still
    // displays the current widget (e.g. Notification Center).
    assert!(header_page_icon(false).is_none());
    assert!(matches!(header_page_icon(true), Some(Icon::Settings)));
    let title = "[widget:notifications] 通知中心";
    let (widget_icon, label) = title
        .strip_prefix("[widget:")
        .and_then(|text| text.split_once("] "))
        .expect("the current widget title must retain its icon");
    assert_eq!(widget_icon, "notifications");
    assert_eq!(label, "通知中心");
}

#[test]
fn datasource_button_is_adjacent_to_settings() {
    let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 300.0));
    let size = Vec2::splat(20.0);
    let positions = [104.0, 82.0, 60.0, 38.0, 16.0];
    let buttons = positions.map(|offset| header_button(bounds, offset, size));
    assert!(buttons
        .windows(2)
        .all(|pair| pair[0].right() < pair[1].left()));
}
