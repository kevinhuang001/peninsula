use crate::app::IslandApp;
use eframe::egui;
use peninsula_contracts::{ActionInvocation, ExtensionOutput, NOTIFICATION_CENTER_ID};
use std::time::{Duration, Instant};

impl IslandApp {
    pub(in crate::app) fn update_datasources(&mut self, context: &egui::Context, now: Instant) {
        let revision = self.runtime.source_definition_revision();
        if self.datasource_icons.needs_sync(revision) {
            let results =
                self.datasource_icons
                    .sync(context, revision, self.runtime.source_icons());
            self.runtime.report_source_icons(results);
        }
        let repaint = context.clone();
        if self
            .runtime
            .poll_sources(now, move || repaint.request_repaint())
        {
            context.request_repaint();
        }
    }

    pub(in crate::app) fn update_extensions(&mut self, context: &egui::Context, now: Instant) {
        let (repaint, searches) = self.runtime.tick_extensions(
            now,
            self.capsule_state.state.expanded && !self.surfaces.settings_open,
            self.preferences.mascot_enabled,
        );
        if repaint || !searches.is_empty() {
            context.request_repaint();
        }
        for result in searches {
            self.surfaces.settings_view.apply_search_result(
                &result.extension_id,
                &result.setting_key,
                &result.query,
                result.result,
            );
        }
        self.refresh_settings_snapshot(context);
    }

    fn refresh_settings_snapshot(&mut self, context: &egui::Context) {
        let host = &self.runtime.extensions;
        let revision = host.registry_revision();
        if self.settings_revision == revision {
            return;
        }
        if self.preferences.sync_contributions(host.registry()) {
            if let Err(error) = self.preferences.save() {
                eprintln!("Unable to save contribution preferences: {error}");
            }
            context.request_repaint();
        }
        self.preferences.read_contribution_settings(host);
        self.settings_revision = revision;
    }

    pub(in crate::app) fn apply_extension_output(
        &mut self,
        output: ExtensionOutput,
        context: &egui::Context,
    ) {
        if self
            .runtime
            .accept_output(output, Instant::now(), self.preferences.mascot_enabled)
        {
            context.request_repaint();
        }
    }

    pub(in crate::app) fn dispatch_widget_action(
        &mut self,
        invocation: ActionInvocation,
        now: Instant,
        context: &egui::Context,
    ) {
        if invocation.source_extension_id.as_str() == NOTIFICATION_CENTER_ID {
            self.dispatch_center_action(invocation, now, context);
        } else {
            match self
                .runtime
                .dispatch_action(invocation, now, self.preferences.mascot_enabled)
            {
                Ok(true) => context.request_repaint(),
                Ok(false) => (),
                Err(error) => eprintln!("Widget action failed: {error}"),
            }
        }
    }

    pub(in crate::app) fn request_next_frame(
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
        let quiet_wake = (!self.preferences.quiet_hours.periods().is_empty())
            .then_some(now + Duration::from_secs(30));
        let wake = self
            .runtime
            .next_wake(
                now,
                !self.capsule_state.state.expanded,
                (self.capsule_state.state.expanded && !self.surfaces.settings_open)
                    .then_some(&self.capsule_state.active_widget),
            )
            .into_iter()
            .chain(quiet_wake)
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
