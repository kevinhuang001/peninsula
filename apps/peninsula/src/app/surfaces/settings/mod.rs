mod sync;

mod forms;
mod model;
mod notifications;
mod preferences;
pub(in crate::app) mod quiet_hours;
mod quiet_view;
mod startup;
pub(in crate::app) mod theme;
mod view;

pub(in crate::app) use forms::toggle as core_toggle;
pub use preferences::AppPreferences;
pub(in crate::app) use preferences::SettingsEdit;
pub use view::SettingsView;
