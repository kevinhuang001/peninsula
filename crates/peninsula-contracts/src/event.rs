use crate::{ExtensionId, Notification, NotificationKey, Prompt, ScheduledTask};

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Event {
    NotificationPublished,
    Custom(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExtensionOutput {
    pub events: Vec<Event>,
    pub mascot_events: Vec<String>,
    pub invalidated: Vec<ExtensionId>,
    pub notifications: Vec<Notification>,
    pub resolved_notifications: Vec<NotificationKey>,
    pub schedule: Vec<ScheduledTask>,
    pub cancel_tasks: Vec<String>,
    pub prompts: Vec<Prompt>,
}
