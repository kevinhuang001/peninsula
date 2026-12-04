use super::ApplicationRuntime;
use peninsula_contracts::{ActionInvocation, Event, ExtensionId, ExtensionOutput, HostScheduler};
use peninsula_core::extensions::SettingSearchResult;
use std::time::Instant;

impl ApplicationRuntime {
    pub(in crate::app) fn poll_sources(
        &mut self,
        now: Instant,
        wake: impl Fn() + Clone + Send + 'static,
    ) -> bool {
        self.sync_sources(now);
        let mut repaint = false;
        for pending_alert in self.datasources.poll(now, &self.secret_store, wake) {
            if !self
                .extensions
                .accepts_notification(&pending_alert.notification.source_id)
                || !self
                    .datasources
                    .accepts_notification(&pending_alert.notification.source_id)
            {
                continue;
            }
            let notification_id = pending_alert.notification.id.clone();
            if let Err(error) = self.datasources.prepare_alert(
                &pending_alert.source_id,
                &notification_id,
                pending_alert.alerted_at_ms,
            ) {
                eprintln!("Unable to prepare data-source alert persistence: {error}");
                continue;
            }
            match self.notifications.try_publish(pending_alert.notification) {
                Ok(accepted) => {
                    if let Err(error) = self.datasources.alert_accepted(
                        &pending_alert.source_id,
                        &notification_id,
                        pending_alert.alerted_at_ms,
                    ) {
                        eprintln!("Unable to persist data-source alert time: {error}");
                    }
                    if accepted {
                        self.scheduler.on_event(Event::NotificationPublished);
                        repaint = true;
                    }
                }
                Err(error) => {
                    self.datasources
                        .cancel_pending_alert(&pending_alert.source_id, &notification_id);
                    eprintln!("Unable to accept data-source notification: {error}");
                }
            }
        }
        repaint
    }

    pub(in crate::app) fn tick_extensions(
        &mut self,
        now: Instant,
        visible: bool,
        mascot_enabled: bool,
    ) -> (bool, Vec<SettingSearchResult>) {
        self.extensions.set_visible(visible);
        let mut repaint = false;
        for output in self.extensions.update(now) {
            repaint |= self.accept_output(output, now, mascot_enabled);
        }
        let searches = self.extensions.take_setting_search_results();
        let tasks = self.extensions.drain_context_tasks();
        repaint |= self.accept_output(tasks, now, mascot_enabled);
        self.scheduler.due_tasks(now);
        let events: Vec<_> = self.scheduler.drain_events().collect();
        for event in events {
            for output in self.extensions.on_event(&event, now) {
                repaint |= self.accept_output(output, now, mascot_enabled);
            }
        }
        (repaint, searches)
    }

    pub(in crate::app) fn accept_output(
        &mut self,
        output: ExtensionOutput,
        now: Instant,
        mascot_enabled: bool,
    ) -> bool {
        // Context task drains and idle extensions return empty output each pass.
        // Requesting a repaint for those creates a permanent busy render loop.
        if output == ExtensionOutput::default() {
            return false;
        }
        let repaint = !output.invalidated.is_empty()
            || !output.notifications.is_empty()
            || !output.resolved_notifications.is_empty()
            || !output.events.is_empty()
            || !output.mascot_events.is_empty();
        for extension_id in output.invalidated {
            self.scheduler.invalidate(&extension_id);
        }
        for task_id in output.cancel_tasks {
            self.scheduler.cancel(&task_id);
        }
        for task in output.schedule {
            self.scheduler.schedule_at(&task.task_id, task.deadline);
        }
        for event in output.events {
            self.scheduler.on_event(event);
        }
        for event in &output.mascot_events {
            if mascot_enabled {
                self.mascot
                    .event(event, &self.extensions.mascot_sources(), now);
            }
        }
        for key in &output.resolved_notifications {
            self.notifications.acknowledge(key);
        }
        let accepted: Vec<_> = output
            .notifications
            .into_iter()
            .filter(|notification| {
                self.notifications
                    .publish_if_enabled(notification.clone(), |id| {
                        self.extensions.accepts_notification(id)
                    })
            })
            .collect();
        if !accepted.is_empty() {
            self.extensions.on_notifications_committed(&accepted);
            self.scheduler.on_event(Event::NotificationPublished);
        }
        repaint
    }

    pub(in crate::app) fn dispatch_action(
        &mut self,
        invocation: ActionInvocation,
        now: Instant,
        mascot_enabled: bool,
    ) -> Result<bool, String> {
        let output =
            self.extensions
                .on_action(&invocation.source_extension_id, invocation.action, now)?;
        Ok(self.accept_output(output, now, mascot_enabled))
    }

    pub(in crate::app) fn invalidate_pending_views(&mut self) {
        for id in self.scheduler.take_invalidated() {
            self.extensions.invalidate_views(&id);
        }
    }

    pub(in crate::app) fn next_wake(
        &self,
        now: Instant,
        collapsed: bool,
        active_widget: Option<&ExtensionId>,
    ) -> Option<Instant> {
        self.scheduler
            .next_deadline()
            .into_iter()
            .chain(self.datasources.next_wake())
            .chain(self.sources.retry_at())
            .chain(self.extensions.next_wake(now, collapsed, active_widget))
            .chain(self.notifications.next_deadline())
            .min()
    }
}
