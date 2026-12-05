//! Data contracts shared by the application, renderer and extension runtime.

mod action;
mod descriptor;
mod diagnostics;
mod event;
mod identity;
pub mod mascot;
mod notification;
mod scheduling;
mod schema;
mod surfaces;
pub mod view;

pub use action::{Action, ActionInvocation, AlertInteraction};
pub use descriptor::{
    Capability, ContributionDescriptor, ContributionKind, ExecutionPolicy, ExtensionDescriptor,
};
pub use diagnostics::{DiagnosticCheck, DiagnosticStatus};
pub use event::{Event, ExtensionOutput};
pub use identity::{ExtensionId, IdError};
pub use notification::{
    Notification, NotificationAction, NotificationAlertView, NotificationCenterItemView,
    NotificationKey, NotificationPresentation, NotificationPriority, NotificationStatus,
};
pub use scheduling::{HostScheduler, ScheduledTask};
pub use schema::{
    settings_defaults, validate_schema, ActivationRule, Constraints, DurationDisplay, EditorHint,
    ReloadPolicy, SearchOption, SearchSchema, SearchSelection, SettingPresentation, SettingSchema,
    SettingValue, Settings, ValueType,
};
pub use surfaces::{CapsuleView, CapsuleVisibility, Prompt, PromptLayer, WidgetVisibility};
pub use view::{ViewNode, WidgetView};

/// Host-owned notification center contribution.
pub const NOTIFICATION_CENTER_ID: &str = "builtin.notifications/center";
