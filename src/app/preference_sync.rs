use super::{settings, IslandApp};
use eframe::egui;
use std::time::{Duration, Instant};

impl IslandApp {
    pub(super) fn apply_preferences(&mut self, context: &egui::Context) {
        context.request_repaint();
        self.extensions
            .apply_contribution_preferences(self.preferences.contribution_preferences());
        let mut save_error = self.write_contribution_settings().into_iter().next();
        for page in self.preferences.pages.clone() {
            match self
                .extensions
                .update_settings(&page.descriptor.id, page.values)
            {
                Ok(output) => self.apply_extension_output(output, context),
                Err(error) => {
                    eprintln!("Unable to save extension settings: {error}");
                    if save_error.is_none() {
                        save_error = Some(format!("{}: {error}", page.descriptor.name));
                    }
                }
            }
            if let Err(error) = self
                .extensions
                .set_enabled(&page.descriptor.id, page.enabled)
            {
                eprintln!("Unable to change extension lifecycle: {error}");
            }
        }
        self.preferences.read_extension_settings(&self.extensions);
        self.preferences
            .read_contribution_settings(&self.extensions);
        settings::theme::install(
            context,
            self.preferences.accent_color,
            self.preferences.text_scale,
        );
        if let Err(error) = self.preferences.save() {
            eprintln!("Unable to save settings: {error}");
            if save_error.is_none() {
                save_error = Some(error.to_string());
            }
        }
        self.settings_view.set_save_error(save_error);
    }

    pub(super) fn finish_settings_frame(&mut self, context: &egui::Context, now: Instant) {
        // Data-source details and Notifications edit the same records.
        let errors = self.write_contribution_settings();
        if self.settings_open {
            if let Some(error) = errors.into_iter().last() {
                self.settings_view.set_save_error(Some(error));
            }
        }
        self.datasources.apply_contributions(&self.extensions);

        if self.settings_open {
            for request in self.settings_view.take_due_searches(&self.preferences, now) {
                if let Err(error) = self.extensions.search_setting(
                    &request.extension_id,
                    &request.setting_key,
                    &request.query,
                ) {
                    self.settings_view.apply_search_result(
                        &request.extension_id,
                        &request.setting_key,
                        &request.query,
                        Err(error),
                    );
                }
            }
        }
        if self.settings_open
            && (self.extensions.has_setting_searches()
                || self.settings_view.has_searches_in_flight())
        {
            context.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn write_contribution_settings(&mut self) -> Vec<String> {
        let mut errors = Vec::new();
        for (id, values) in &self.preferences.contribution_values {
            if self.extensions.configured_contribution_settings(id) == Some(values) {
                continue;
            }
            if let Err(error) = self
                .extensions
                .update_contribution_settings(id, values.clone())
            {
                eprintln!("Unable to save contribution settings: {error}");
                errors.push(format!("{id}: {error}"));
            }
        }
        errors
    }
}
