use super::{
    opencli::opencli_version_supported, BilibiliExtension, NotificationPresentationProvider,
    UnreadIncrease, OPEN_MESSAGES_ACTION,
};

#[test]
fn unread_plugin_requires_opencli_two_or_newer() {
    assert!(!opencli_version_supported("1.9.9"));
    assert!(opencli_version_supported("2.0.0"));
    assert!(opencli_version_supported("OpenCLI 2.1.3"));
}
#[test]
fn unread_alert_lists_new_items_as_one_sentence() {
    let mut extension = BilibiliExtension::default();
    let increases = [
        UnreadIncrease {
            category: "我的消息".into(),
            increase: 1,
        },
        UnreadIncrease {
            category: "回复我的".into(),
            increase: 2,
        },
        UnreadIncrease {
            category: "收到的赞".into(),
            increase: 3,
        },
        UnreadIncrease {
            category: "系统通知".into(),
            increase: 4,
        },
    ];
    assert_eq!(
        extension.unread_notification(&increases[..1]).body,
        "新增1条我的消息。"
    );
    let notification = extension.unread_notification(&increases);
    assert_eq!(
        notification.body,
        "新增1条我的消息，新增2条回复消息，新增3条点赞消息，新增4条系统通知。"
    );
    let alert = extension.alert_view(&notification);
    assert_eq!(alert.actions[0].id, OPEN_MESSAGES_ACTION);
    assert_eq!(alert.actions[0].label, "查看消息");
}
