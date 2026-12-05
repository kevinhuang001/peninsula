//! In-process extension runtime and notification presentation contracts.

mod presentation;
mod runtime;

pub use presentation::NotificationPresentationProvider;
pub use runtime::{RuntimeExtension, SettingSearchTask};
