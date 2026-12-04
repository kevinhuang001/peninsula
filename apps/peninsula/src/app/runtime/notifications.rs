use super::ApplicationRuntime;
use peninsula_contracts::{
    Action, AlertInteraction, Notification, NotificationAlertView, NotificationKey, WidgetView,
};
use peninsula_core::notifications::{self, NotificationCenterEntry};
use std::time::Instant;

impl ApplicationRuntime {
    pub(in crate::app) fn advance_alert(
        &mut self,
        now: Instant,
        settings_open: bool,
        suppressed: bool,
        quiet: bool,
    ) -> (bool, Option<Notification>) {
        self.notifications.retain_alert_sources(|id| {
            self.extensions.accepts_notification(id) || self.datasources.accepts_notification(id)
        });
        if suppressed {
            self.notifications.suppress_alert();
        }
        let opened = self
            .notifications
            .update(now, !settings_open && !suppressed, quiet);
        (opened, self.notifications.current().cloned())
    }

    pub(in crate::app) fn alert_view(
        &self,
        notification: &Notification,
    ) -> (NotificationAlertView, usize) {
        (
            self.extensions
                .notification_presentation(notification)
                .alert,
            self.notifications.policy().max_alert_actions,
        )
    }

    pub(in crate::app) fn notification_revision(&self) -> u64 {
        self.notifications.revision()
    }

    pub(in crate::app) fn notification_center_view(&self, page: usize) -> WidgetView {
        let entries: Vec<_> = self
            .notifications
            .pending()
            .map(|notice| NotificationCenterEntry {
                key: notice.key(),
                view: self
                    .extensions
                    .notification_presentation(notice)
                    .center_item,
            })
            .collect();
        notifications::widget_view(&entries, page)
    }

    pub(in crate::app) fn notification_page_count(&self) -> usize {
        self.notifications
            .pending_count()
            .div_ceil(notifications::CENTER_PAGE_SIZE)
            .max(1)
    }

    pub(in crate::app) fn keep_alert_visible(&mut self, now: Instant) {
        self.notifications.keep_alert_visible(now);
    }

    pub(in crate::app) fn handle_alert(
        &mut self,
        interaction: AlertInteraction,
        notice: &Notification,
    ) {
        match interaction {
            AlertInteraction::Close => self.notifications.dismiss_alert(),
            AlertInteraction::Acknowledge => {
                self.notifications.acknowledge(&notice.key());
            }
            AlertInteraction::RunAction(action) => {
                if let Err(error) = self.extensions.on_notification_action(notice, &action) {
                    eprintln!("Notification action {} failed: {error}", action.id);
                }
                // A clicked action acknowledges the notice even if delivery fails.
                self.notifications.acknowledge(&notice.key());
            }
        }
    }

    pub(in crate::app) fn handle_notification_center(
        &mut self,
        action: Action,
        now: Instant,
    ) -> bool {
        match action {
            Action::Custom(id) if id == "core.notifications.clear_all" => {
                self.notifications.acknowledge_all();
            }
            Action::Custom(id) => {
                if let Some(key) = id
                    .strip_prefix("core.notifications.acknowledge:")
                    .and_then(NotificationKey::from_stable_id)
                {
                    self.notifications.acknowledge(&key);
                }
            }
            Action::Select(id) => {
                return NotificationKey::from_stable_id(&id)
                    .is_some_and(|key| self.notifications.show_again(&key, now));
            }
            _ => (),
        }
        false
    }
}
