use crate::app::IslandApp;
use eframe::egui;
use peninsula_contracts::{Action, ActionInvocation, AlertInteraction, Notification, WidgetView};
use std::{sync::Arc, time::Instant};

mod view;
pub(in crate::app) use view::AlertSurface;

const CENTER_PAGE_ACTION_PREFIX: &str = "core.notifications.page:";

pub(in crate::app) struct NotificationFrame {
    pub scheduled_quiet: bool,
    pub do_not_disturb: bool,
    pub alert: Option<Notification>,
}

impl IslandApp {
    pub(in crate::app) fn update_notifications(
        &mut self,
        context: &egui::Context,
        now: Instant,
        unlock_active: bool,
    ) -> NotificationFrame {
        let scheduled_quiet = self.preferences.quiet_hours.is_scheduled_now();
        if !scheduled_quiet {
            self.surfaces.quiet_bypassed = false;
        }
        let do_not_disturb = self.preferences.quiet_hours.manual_enabled
            || (scheduled_quiet && !self.surfaces.quiet_bypassed);
        let (opened, notice) = self.runtime.advance_alert(
            now,
            self.surfaces.settings_open,
            unlock_active,
            do_not_disturb,
        );
        if opened {
            self.capsule_state.state.show_notification();
            context.request_repaint();
        }
        if notice.is_none() {
            self.capsule_state.state.close_notification();
        }
        if let Some(notification) = &notice {
            let key = notification.key();
            if self
                .surfaces
                .alert_surface
                .as_ref()
                .is_none_or(|(previous, _)| *previous != key)
            {
                let (data, max_actions) = self.runtime.alert_view(notification);
                self.surfaces.alert_surface =
                    Some((key.clone(), AlertSurface::new(&key, data, max_actions)));
            }
        } else {
            self.surfaces.alert_surface = None;
        }
        NotificationFrame {
            scheduled_quiet,
            do_not_disturb,
            alert: notice,
        }
    }

    pub(in crate::app) fn notification_center_view(&mut self) -> Arc<WidgetView> {
        let key = (
            self.runtime.notification_revision(),
            self.surfaces.notification_center_page,
        );
        if self
            .surfaces
            .center_view
            .as_ref()
            .is_none_or(|(previous, _)| *previous != key)
        {
            let view = self
                .runtime
                .notification_center_view(self.surfaces.notification_center_page);
            self.surfaces.center_view = Some((key, Arc::new(view)));
        }
        self.surfaces.center_view.as_ref().unwrap().1.clone()
    }

    pub(in crate::app) fn clamp_notification_center_page(&mut self) {
        let page_count = self.runtime.notification_page_count();
        self.surfaces.notification_center_page = self
            .surfaces
            .notification_center_page
            .min(page_count.saturating_sub(1));
    }

    pub(in crate::app) fn handle_alert_interaction(
        &mut self,
        interaction: AlertInteraction,
        notification: &Notification,
    ) {
        self.runtime.handle_alert(interaction, notification);
    }

    pub(in crate::app) fn dispatch_center_action(
        &mut self,
        invocation: ActionInvocation,
        now: Instant,
        context: &egui::Context,
    ) {
        if let Action::Custom(id) = &invocation.action {
            if let Some(page) = id
                .strip_prefix(CENTER_PAGE_ACTION_PREFIX)
                .and_then(|value| value.parse().ok())
            {
                self.surfaces.notification_center_page = page;
            }
        }
        if self
            .runtime
            .handle_notification_center(invocation.action, now)
        {
            self.capsule_state.state.show_notification();
        }
        context.request_repaint();
    }
}

#[cfg(test)]
mod rendering_tests;
