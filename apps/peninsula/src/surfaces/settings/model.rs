#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(super) enum Section {
    #[default]
    General,
    Capsule,
    Components,
    Notifications,
    QuietHours,
    Extensions,
    Secrets,
    About,
}
impl Section {
    pub const ALL: [Self; 8] = [
        Self::General,
        Self::Capsule,
        Self::Components,
        Self::Notifications,
        Self::QuietHours,
        Self::Extensions,
        Self::Secrets,
        Self::About,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "通用",
            Self::Capsule => "胶囊",
            Self::Components => "组件",
            Self::Notifications => "通知",
            Self::QuietHours => "免打扰",
            Self::Extensions => "扩展",
            Self::Secrets => "秘密",
            Self::About => "关于",
        }
    }
}
#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
