use super::*;
#[test]
fn navigation_includes_the_notification_manager() {
    assert_eq!(
        Section::ALL.map(Section::label),
        [
            "通用",
            "胶囊",
            "组件",
            "通知",
            "免打扰",
            "扩展",
            "秘密",
            "关于"
        ]
    );
}
