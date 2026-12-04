use crate::{ExtensionId, NotificationAction};

#[derive(Clone, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    Toggle,
    Advance,
    Reset,
    Select(String),
    SetText {
        key: String,
        value: String,
    },
    /// Normalized slider position, from 0 to 10,000 basis points.
    SetProgress {
        key: String,
        basis_points: u16,
    },
    Dismiss,
    Custom(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AlertInteraction {
    Close,
    Acknowledge,
    RunAction(NotificationAction),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionInvocation {
    pub source_extension_id: ExtensionId,
    pub action: Action,
}
