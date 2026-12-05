pub(super) mod dashboard;
pub(super) mod datasource;
pub(super) mod notifications;
pub(super) mod settings;
pub(super) mod unlock;

use peninsula_contracts::{NotificationKey, WidgetView};
use std::sync::Arc;

pub(super) struct Surfaces {
    pub(crate) datasource_view: datasource::DataSourceView,
    pub(crate) datasource_open: bool,
    pub(crate) settings_view: settings::SettingsView,
    pub(crate) settings_open: bool,
    pub(crate) dashboard_open: bool,
    notification_center_page: usize,
    center_view: Option<((u64, usize), Arc<WidgetView>)>,
    pub(crate) alert_surface: Option<(NotificationKey, notifications::AlertSurface)>,
    pub(crate) quiet_bypassed: bool,
}

impl Surfaces {
    pub(super) fn new(settings_view: settings::SettingsView) -> Self {
        Self {
            datasource_view: datasource::DataSourceView::default(),
            datasource_open: false,
            settings_view,
            settings_open: false,
            dashboard_open: false,
            notification_center_page: 0,
            center_view: None,
            alert_surface: None,
            quiet_bypassed: false,
        }
    }
}
