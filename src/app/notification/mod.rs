use super::IslandApp;
use crate::{
    contracts::{
        Action, ActionInvocation, AlertInteraction, Notification, NotificationKey, WidgetView,
    },
    core::notifications::{self, NotificationCenterEntry},
};
use eframe::egui;
use std::{sync::Arc, time::Instant};

mod view;
pub(super) use view::AlertSurface;

const CLEAR_ALL_ACTION: &str = "core.notifications.clear_all";
const ACKNOWLEDGE_ACTION_PREFIX: &str = "core.notifications.acknowledge:";
const CENTER_PAGE_ACTION_PREFIX: &str = "core.notifications.page:";

pub(super) struct NotificationFrame {
    pub scheduled_quiet: bool,
    pub do_not_disturb: bool,
    pub alert: Option<Notification>,
}

impl IslandApp {
    pub(super) fn update_notifications(
        &mut self,
        context: &egui::Context,
        now: Instant,
        unlock_active: bool,
    ) -> NotificationFrame {
        self.runtime.notifications.retain_alert_sources(|id| {
            self.runtime.extensions.accepts_notification(id)
                || self.runtime.datasources.accepts_notification(id)
        });
        self.preferences.refresh_status(&self.runtime.extensions);
        let scheduled_quiet = self.preferences.quiet_hours.is_scheduled_now();
        if !scheduled_quiet {
            self.surfaces.quiet_bypassed = false;
        }
        let do_not_disturb = self.preferences.quiet_hours.manual_enabled
            || (scheduled_quiet && !self.surfaces.quiet_bypassed);
        if unlock_active {
            self.runtime.notifications.suppress_alert();
        }
        if self.runtime.notifications.update(
            now,
            !self.surfaces.settings_open && !unlock_active,
            do_not_disturb,
        ) {
            self.capsule_state.state.show_notification();
            context.request_repaint();
        }
        let notice = self.runtime.notifications.current().cloned();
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
                let data = self
                    .runtime
                    .extensions
                    .notification_presentation(notification)
                    .alert;
                self.surfaces.alert_surface = Some((
                    key.clone(),
                    AlertSurface::new(
                        &key,
                        data,
                        self.runtime.notifications.policy().max_alert_actions,
                    ),
                ));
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

    pub(super) fn notification_center_view(&mut self) -> Arc<WidgetView> {
        let key = (
            self.runtime.notifications.revision(),
            self.surfaces.notification_center_page,
        );
        if self
            .surfaces
            .center_view
            .as_ref()
            .is_none_or(|(previous, _)| *previous != key)
        {
            let entries: Vec<_> = self
                .runtime
                .notifications
                .pending()
                .map(|notification| NotificationCenterEntry {
                    key: notification.key(),
                    view: self
                        .runtime
                        .extensions
                        .notification_presentation(notification)
                        .center_item,
                })
                .collect();
            let view = notifications::widget_view(&entries, self.surfaces.notification_center_page);
            self.surfaces.center_view = Some((key, Arc::new(view)));
        }
        self.surfaces.center_view.as_ref().unwrap().1.clone()
    }

    pub(super) fn clamp_notification_center_page(&mut self) {
        let page_size = notifications::CENTER_PAGE_SIZE;
        let page_count = self
            .runtime
            .notifications
            .pending_count()
            .div_ceil(page_size)
            .max(1);
        self.surfaces.notification_center_page = self
            .surfaces
            .notification_center_page
            .min(page_count.saturating_sub(1));
    }

    pub(super) fn handle_alert_interaction(
        &mut self,
        interaction: AlertInteraction,
        notification: &Notification,
    ) {
        let key = notification.key();
        match interaction {
            AlertInteraction::Close => self.runtime.notifications.dismiss_alert(),
            AlertInteraction::Acknowledge => {
                self.runtime.notifications.acknowledge(&key);
            }
            AlertInteraction::RunAction(action) => {
                self.runtime
                    .notifications
                    .record_action(key.clone(), action.clone());
                if let Err(error) = self
                    .runtime
                    .extensions
                    .on_notification_action(notification, &action)
                {
                    eprintln!("Notification action {} failed: {error}", action.id);
                }
                // Clicking any extension action acknowledges the notification,
                // even when the extension reports an error.
                self.runtime.notifications.acknowledge(&key);
            }
        }
    }

    pub(super) fn dispatch_center_action(
        &mut self,
        invocation: ActionInvocation,
        now: Instant,
        context: &egui::Context,
    ) {
        let mut opened = false;
        let (dispatcher, notifications) = (
            &mut self.runtime.action_dispatcher,
            &mut self.runtime.notifications,
        );
        let result = dispatcher.dispatch(invocation, |action| {
            match &action.action {
                Action::Custom(id) if id == CLEAR_ALL_ACTION => {
                    notifications.acknowledge_all();
                }
                Action::Custom(id) if id.starts_with(CENTER_PAGE_ACTION_PREFIX) => {
                    if let Ok(page) = id[CENTER_PAGE_ACTION_PREFIX.len()..].parse::<usize>() {
                        self.surfaces.notification_center_page = page;
                    }
                }
                Action::Custom(id) if id.starts_with(ACKNOWLEDGE_ACTION_PREFIX) => {
                    if let Some(key) =
                        NotificationKey::from_stable_id(&id[ACKNOWLEDGE_ACTION_PREFIX.len()..])
                    {
                        notifications.acknowledge(&key);
                    }
                }
                Action::Select(id) => {
                    if let Some(key) = NotificationKey::from_stable_id(id) {
                        opened = notifications.show_again(&key, now);
                    }
                }
                _ => {}
            }
            Ok(())
        });
        if let Err(error) = result {
            eprintln!("Notification center action failed: {error}");
        }
        if opened {
            self.capsule_state.state.show_notification();
        }
        context.request_repaint();
    }
}

#[cfg(test)]
mod rendering_tests;
