mod sync;

mod forms;
mod model;
mod notifications;
mod preferences;
pub(crate) mod quiet_hours;
mod quiet_view;
mod startup;
pub(crate) mod theme;
mod view;

pub(crate) use forms::toggle as core_toggle;
pub use preferences::AppPreferences;
pub(crate) use preferences::SettingsEdit;
pub use view::SettingsView;
