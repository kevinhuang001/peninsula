use super::{
    components::{form_surface, form_width, runtime_row, section_title},
    DataSourceView,
};
use crate::app::surfaces::settings::{core_toggle, AppPreferences, SettingsEdit};
use eframe::egui;
use peninsula_contracts::{ExtensionId, SettingValue, Settings};
use peninsula_core::datasource::{self, SourceSnapshot};

impl DataSourceView {
    /// These are the same contribution preferences shown in Settings.
    /// Source polling follows the resulting Capsule/Notification states.
    pub(super) fn presentation_settings(
        &mut self,
        ui: &mut egui::Ui,
        source: &SourceSnapshot,
        preferences: &mut AppPreferences,
    ) {
        section_title(ui, "显示与提醒", "与设置中的胶囊、通知配置同步");
        if source.metrics.is_empty() {
            if let Ok(id) = datasource::capsule_id(&source.id) {
                self.preferences_dirty |= capsule_row(ui, preferences, &id);
            }
            if let Ok(id) = datasource::notification_id(&source.id) {
                self.preferences_dirty |=
                    notification_rows(ui, preferences, id, source.min_alert_interval_ms, 6.0);
            }
            return;
        }

        for metric in &source.metrics {
            form_surface(ui).show(ui, |ui| {
                ui.set_width(form_width(ui).min(676.0));
                ui.label(egui::RichText::new(&metric.name).strong());
                ui.add_space(2.0);
                if let Ok(id) = datasource::metric_capsule_id(&source.id, &metric.id) {
                    self.preferences_dirty |= capsule_row(ui, preferences, &id);
                }
                if metric.has_alert {
                    if let Ok(id) = datasource::metric_notification_id(&source.id, &metric.id) {
                        self.preferences_dirty |=
                            notification_rows(ui, preferences, id, metric.alert_interval_ms, 0.0);
                    }
                }
            });
            ui.add_space(6.0);
        }
    }
}

fn capsule_row(ui: &mut egui::Ui, preferences: &mut AppPreferences, id: &ExtensionId) -> bool {
    let mut enabled = preferences.is_enabled(id);
    let mut changed = false;
    runtime_row(ui, "胶囊显示", |ui| {
        changed = core_toggle(ui, &mut enabled, "胶囊显示")
            && preferences.set_capsule_item_enabled(id, enabled);
    });
    changed
}

fn notification_rows(
    ui: &mut egui::Ui,
    preferences: &mut AppPreferences,
    id: ExtensionId,
    default_cooldown_ms: u64,
    row_gap: f32,
) -> bool {
    let Some(mut enabled) = preferences
        .pages
        .iter()
        .flat_map(|page| &page.descriptor.contributions)
        .find(|entry| entry.id == id)
        .map(|descriptor| preferences.contribution_enabled(descriptor))
    else {
        return false;
    };

    let mut changed = false;
    if row_gap > 0.0 {
        ui.add_space(row_gap);
    }
    runtime_row(ui, "通知提醒", |ui| {
        if core_toggle(ui, &mut enabled, "通知提醒") {
            preferences.set_contribution_enabled(id.clone(), enabled);
            changed = true;
        }
    });
    if row_gap > 0.0 {
        ui.add_space(row_gap);
    }

    let values = preferences
        .contribution_values
        .entry(id.clone())
        .or_insert_with(|| {
            let mut values = Settings::new();
            values.insert(
                "cooldown".into(),
                SettingValue::Duration(default_cooldown_ms),
            );
            values
        });
    let mut values_changed = false;
    if let Some(SettingValue::Duration(ms)) = values.get_mut("cooldown") {
        runtime_row(ui, "最短提醒间隔", |ui| {
            let mut minutes = (*ms).div_ceil(60_000).clamp(1, 43_200);
            if ui
                .add(
                    egui::DragValue::new(&mut minutes)
                        .range(1..=43_200)
                        .suffix(" 分钟"),
                )
                .changed()
            {
                *ms = minutes * 60_000;
                values_changed = true;
            }
        });
    }
    if values_changed {
        preferences
            .edits
            .insert(SettingsEdit::ContributionValues(id));
    }
    changed || values_changed
}
