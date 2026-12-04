use crate::app::surfaces::settings::{self, SettingsEdit};
use crate::app::IslandApp;
use eframe::egui;
use std::time::Instant;

impl IslandApp {
    pub(in crate::app) fn apply_preferences(&mut self, context: &egui::Context) {
        context.request_repaint();
        let mut save_error = None;
        let mut apply_notice = None;
        // Save application preferences before publishing changed consumer switches.
        // Failed saves leave pending switch edits available for the next explicit edit.
        let edits = std::mem::take(&mut self.preferences.edits);
        let app_save = self.preferences.save();
        for edit in edits {
            let result = match edit {
                SettingsEdit::ExtensionValues(id) => {
                    let Some(page) = self
                        .preferences
                        .pages
                        .iter()
                        .find(|page| page.descriptor.id == id)
                    else {
                        continue;
                    };
                    let values = page.values.clone();
                    let result = self.runtime.extensions.update_settings(&id, values);
                    let error = match result {
                        Ok(result) => {
                            self.apply_extension_output(result.output, context);
                            if let Some(error) = result.runtime_failure {
                                apply_notice =
                                    Some(format!("配置已保存，但运行时应用失败：{error}"));
                            } else if result.restart_required {
                                apply_notice
                                    .get_or_insert_with(|| "配置已保存，重启应用后生效。".into());
                            }
                            Ok(())
                        }
                        Err(error) => Err(format!("{id}: {error}")),
                    };
                    self.preferences
                        .refresh_extension_settings(&self.runtime.extensions, &id);
                    error
                }
                SettingsEdit::ExtensionEnabled(id) => {
                    let Some(page) = self
                        .preferences
                        .pages
                        .iter()
                        .find(|page| page.descriptor.id == id)
                    else {
                        continue;
                    };
                    let enabled = page.enabled;
                    let result = self.runtime.extensions.set_enabled(&id, enabled);
                    self.preferences
                        .refresh_extension_settings(&self.runtime.extensions, &id);
                    if let Err(error) = result {
                        apply_notice = Some(format!("{id}：无法切换扩展运行状态：{error}"));
                    }
                    Ok(())
                }
                SettingsEdit::ContributionEnabled(id) => {
                    if app_save.is_ok() {
                        self.runtime.extensions.set_contribution_preference(
                            &id,
                            self.preferences.enabled_override(&id),
                        );
                    } else {
                        self.preferences
                            .edits
                            .insert(SettingsEdit::ContributionEnabled(id));
                    }
                    Ok(())
                }
                SettingsEdit::ContributionValues(id) => {
                    let Some(values) = self.preferences.contribution_values.get(&id).cloned()
                    else {
                        continue;
                    };
                    let result = self
                        .runtime
                        .extensions
                        .update_contribution_settings(&id, values);
                    if let Some(values) = self
                        .runtime
                        .extensions
                        .configured_contribution_settings(&id)
                    {
                        self.preferences
                            .contribution_values
                            .insert(id.clone(), values.clone());
                    }
                    match result {
                        Ok(runtime_failure) => {
                            if let Some(error) = runtime_failure {
                                apply_notice =
                                    Some(format!("配置已保存，但运行时应用失败：{error}"));
                            }
                            Ok(())
                        }
                        Err(error) => Err(format!("{id}: {error}")),
                    }
                }
            };
            if let Err(error) = result {
                eprintln!("Unable to apply setting: {error}");
                save_error.get_or_insert(error);
            }
        }
        settings::theme::install(
            context,
            self.preferences.accent_color,
            self.preferences.text_scale,
        );
        if let Err(error) = app_save {
            eprintln!("Unable to save settings: {error}");
            if save_error.is_none() {
                save_error = Some(error.to_string());
            }
        }
        self.surfaces.settings_view.set_save_error(save_error);
        self.surfaces.settings_view.set_apply_notice(apply_notice);
    }

    pub(in crate::app) fn finish_settings_frame(&mut self, context: &egui::Context, now: Instant) {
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
}
