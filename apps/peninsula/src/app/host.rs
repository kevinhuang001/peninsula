use super::IslandApp;
use eframe::egui;
use peninsula_contracts::NOTIFICATION_CENTER_ID;
use peninsula_contracts::{ActionInvocation, Event, ExtensionOutput, HostScheduler};
use std::time::{Duration, Instant};

impl IslandApp {
    pub(super) fn update_datasources(&mut self, context: &egui::Context, now: Instant) {
        self.datasource_icons
            .sync(context, &mut self.runtime.datasources);
        self.runtime.sync_sources(now);
        let repaint = context.clone();
        for pending_alert in
            self.runtime
                .datasources
                .poll(now, &self.runtime.secret_store, move || {
                    repaint.request_repaint()
                })
        {
            if !self
                .runtime
                .extensions
                .accepts_notification(&pending_alert.notification.source_id)
                || !self
                    .runtime
                    .datasources
                    .accepts_notification(&pending_alert.notification.source_id)
            {
                continue;
            }
            let notification_id = pending_alert.notification.id.clone();
            if let Err(error) = self.runtime.datasources.prepare_alert(
                &pending_alert.source_id,
                &notification_id,
                pending_alert.alerted_at_ms,
            ) {
                eprintln!("Unable to prepare data-source alert persistence: {error}");
                continue;
            }
            match self
                .runtime
                .notifications
                .try_publish(pending_alert.notification)
            {
                Ok(accepted) => {
                    if let Err(error) = self.runtime.datasources.alert_accepted(
                        &pending_alert.source_id,
                        &notification_id,
                        pending_alert.alerted_at_ms,
                    ) {
                        eprintln!("Unable to persist data-source alert time: {error}");
                    }
                    if accepted {
                        self.runtime
                            .scheduler
                            .on_event(Event::NotificationPublished);
                        context.request_repaint();
                    }
                }
                Err(error) => {
                    self.runtime
                        .datasources
                        .cancel_pending_alert(&pending_alert.source_id, &notification_id);
                    eprintln!("Unable to accept data-source notification: {error}");
                }
            }
        }
    }

    pub(super) fn update_extensions(&mut self, context: &egui::Context, now: Instant) {
        self.runtime
            .extensions
            .set_visible(self.capsule_state.state.expanded && !self.surfaces.settings_open);
        for output in self.runtime.extensions.update(now) {
            self.apply_extension_output(output, context);
        }
        for result in self.runtime.extensions.take_setting_search_results() {
            self.surfaces.settings_view.apply_search_result(
                &result.extension_id,
                &result.setting_key,
                &result.query,
                result.result,
            );
            context.request_repaint();
        }
        let context_tasks = self.runtime.extensions.drain_context_tasks();
        self.apply_extension_output(context_tasks, context);
        self.runtime.scheduler.due_tasks(now);
        let events: Vec<_> = self.runtime.scheduler.drain_events().collect();
        for event in events {
            for output in self.runtime.extensions.on_event(&event, now) {
                self.apply_extension_output(output, context);
            }
        }

        self.refresh_settings_snapshot(context);
    }

    fn refresh_settings_snapshot(&mut self, context: &egui::Context) {
        let host = &self.runtime.extensions;
        let revision = (host.registry_revision(), host.contribution_revision());
        if self.settings_revision == revision {
            return;
        }
        if revision.0 != self.settings_revision.0
            && self.preferences.sync_contributions(host.registry())
        {
            if let Err(error) = self.preferences.save() {
                eprintln!("Unable to save contribution preferences: {error}");
            }
            context.request_repaint();
        }
        self.preferences.read_contribution_settings(host);
        self.settings_revision = revision;
    }

    pub(super) fn apply_extension_output(
        &mut self,
        output: ExtensionOutput,
        context: &egui::Context,
    ) {
        // Context task drains and idle extensions return empty output each pass.
        // Requesting a repaint for those creates a permanent busy render loop.
        if output == ExtensionOutput::default() {
            return;
        }
        let repaint = !output.invalidated.is_empty()
            || !output.notifications.is_empty()
            || !output.resolved_notifications.is_empty()
            || !output.events.is_empty()
            || !output.mascot_events.is_empty();
        for extension_id in output.invalidated {
            self.runtime.scheduler.invalidate(&extension_id);
        }
        for task_id in output.cancel_tasks {
            self.runtime.scheduler.cancel(&task_id);
        }
        for task in output.schedule {
            self.runtime
                .scheduler
                .schedule_at(&task.task_id, task.deadline);
        }
        for event in output.events {
            self.runtime.scheduler.on_event(event);
        }
        for event in &output.mascot_events {
            if self.preferences.mascot_enabled {
                self.runtime.mascot.event(
                    event,
                    &self.runtime.extensions.mascot_sources(),
                    Instant::now(),
                );
            }
        }
        for key in &output.resolved_notifications {
            self.runtime.notifications.acknowledge(key);
        }
        let accepted: Vec<_> = output
            .notifications
            .into_iter()
            .filter(|notification| {
                self.runtime
                    .notifications
                    .publish_if_enabled(notification.clone(), |id| {
                        self.runtime.extensions.accepts_notification(id)
                    })
            })
            .collect();
        if !accepted.is_empty() {
            self.runtime
                .extensions
                .on_notifications_committed(&accepted);
            self.runtime
                .scheduler
                .on_event(Event::NotificationPublished);
        }
        if repaint {
            context.request_repaint();
        }
    }

    pub(super) fn dispatch_widget_action(
        &mut self,
        invocation: ActionInvocation,
        now: Instant,
        context: &egui::Context,
    ) {
        if invocation.source_extension_id.as_str() == NOTIFICATION_CENTER_ID {
            self.dispatch_center_action(invocation, now, context);
            return;
        }

        let (dispatcher, extensions) = (
            &mut self.runtime.action_dispatcher,
            &mut self.runtime.extensions,
        );
        let mut output = None;
        let result = dispatcher.dispatch(invocation, |action| {
            match extensions.on_action(&action.source_extension_id, action.action.clone(), now) {
                Ok(extension_output) => {
                    output = Some(extension_output);
                    Ok(())
                }
                Err(error) => Err(error),
            }
        });
        match result {
            Ok(()) => {
                if let Some(output) = output {
                    self.apply_extension_output(output, context);
                }
            }
            Err(error) => eprintln!("Widget action failed: {error}"),
        }
    }

    pub(super) fn request_next_frame(
        &mut self,
        context: &egui::Context,
        now: Instant,
        dragging: bool,
        handoff_active: bool,
    ) {
        // Active services, visible views and Core deadlines determine the next wake.
        // With no running source or pending transition, egui can sleep until input.
        let animated = handoff_active
            || self.capsule_state.state.animating()
            || self.capsule_state.state.hover_pending()
            || !self.capsule_state.widget_height.settled()
            || dragging;
        let extension_wake = self.runtime.extensions.next_wake(
            now,
            !self.capsule_state.state.expanded,
            (self.capsule_state.state.expanded && !self.surfaces.settings_open)
                .then_some(&self.capsule_state.active_widget),
        );
        let quiet_wake = (!self.preferences.quiet_hours.periods().is_empty())
            .then_some(now + Duration::from_secs(30));
        let wake = self
            .runtime
            .scheduler
            .next_deadline()
            .into_iter()
            .chain(self.runtime.datasources.next_wake())
            .chain(self.runtime.sources.retry_at())
            .chain(extension_wake)
            .chain(quiet_wake)
            .chain(self.runtime.notifications.next_deadline())
            .chain(
                self.surfaces
                    .settings_open
                    .then(|| self.surfaces.settings_view.next_search_wake())
                    .flatten(),
            )
            .chain(animated.then_some(now + Duration::from_millis(16)))
            .min();
        if let Some(wake) = wake {
            context.request_repaint_after(wake.saturating_duration_since(Instant::now()));
        }
    }
}
