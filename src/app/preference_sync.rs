use super::{settings, IslandApp};
use eframe::egui;
use std::time::Instant;

impl IslandApp {
    pub(super) fn apply_preferences(&mut self, context: &egui::Context) {
        context.request_repaint();
        self.runtime
            .extensions
            .apply_contribution_preferences(self.preferences.contribution_preferences());
        let mut save_error = self.write_contribution_settings().into_iter().next();
        for page in self.preferences.pages.clone() {
            match self
                .runtime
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
                .runtime
                .extensions
                .set_enabled(&page.descriptor.id, page.enabled)
            {
                eprintln!("Unable to change extension lifecycle: {error}");
                save_error.get_or_insert_with(|| format!("{}: {error}", page.descriptor.name));
            }
        }
        self.preferences
            .read_extension_settings(&self.runtime.extensions);
        self.preferences
            .read_contribution_settings(&self.runtime.extensions);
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
        self.surfaces.settings_view.set_save_error(save_error);
    }

    pub(super) fn finish_settings_frame(&mut self, context: &egui::Context, now: Instant) {
        self.runtime.sync_sources(now);

        if self.surfaces.settings_open {
            for request in self
                .surfaces
                .settings_view
                .take_due_searches(&self.preferences, now)
            {
                let repaint = context.clone();
                if let Err(error) = self.runtime.extensions.search_setting(
                    &request.extension_id,
                    &request.setting_key,
                    &request.query,
                    move || repaint.request_repaint(),
                ) {
                    self.surfaces.settings_view.apply_search_result(
                        &request.extension_id,
                        &request.setting_key,
                        &request.query,
                        Err(error),
                    );
                    context.request_repaint();
                }
            }
        }
    }

    fn write_contribution_settings(&mut self) -> Vec<String> {
        let mut errors = Vec::new();
        for (id, values) in &self.preferences.contribution_values {
            if self.runtime.extensions.configured_contribution_settings(id) == Some(values) {
                continue;
            }
            if let Err(error) = self
                .runtime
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
