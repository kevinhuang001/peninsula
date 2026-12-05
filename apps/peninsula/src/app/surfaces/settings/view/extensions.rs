use super::{
    child, forms, menu_row, search::search_setting, AppPreferences, SettingsView, SECONDARY_TEXT,
};
use crate::app::surfaces::settings::SettingsEdit;
use eframe::egui::{self, Rect};

impl SettingsView {
    pub(super) fn plugins(&mut self, ui: &mut egui::Ui, rect: Rect, prefs: &AppPreferences) {
        if !prefs
            .pages
            .iter()
            .any(|p| Some(&p.descriptor.id) == self.selected.as_ref())
        {
            self.selected = prefs.pages.first().map(|p| p.descriptor.id.clone());
        }
        let mut list = child(ui, rect.shrink(5.0), "settings-plugin-navigation");
        list.add_space(4.0);
        list.label(
            egui::RichText::new("扩展")
                .text_style(egui::TextStyle::Small)
                .color(SECONDARY_TEXT),
        );
        list.add_space(6.0);
        egui::ScrollArea::vertical()
            .id_salt("plugin-names")
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut list, |ui| {
                for page in &prefs.pages {
                    if menu_row(
                        ui,
                        &page.descriptor.id,
                        &page.descriptor.name,
                        self.selected.as_ref() == Some(&page.descriptor.id),
                        Some(page.enabled),
                    ) {
                        self.selected = Some(page.descriptor.id.clone());
                    }
                }
            });
    }

    pub(super) fn extension_form(&mut self, ui: &mut egui::Ui, prefs: &mut AppPreferences) -> bool {
        let Some(id) = self.selected.as_ref() else {
            forms::empty(ui, "没有已注册的扩展");
            return false;
        };
        let Some(page) = prefs.pages.iter_mut().find(|p| &p.descriptor.id == id) else {
            return false;
        };
        forms::section(ui, "系统管理");
        let enabled_changed = forms::boolean(ui, "启用扩展", &mut page.enabled);
        let mut values_changed = false;
        forms::value(ui, "当前状态", &page.status);
        forms::section(ui, "插件设置");
        if page.descriptor.settings.is_empty() {
            forms::value(ui, "配置", "无需额外配置");
        }
        let extension_id = page.descriptor.id.clone();
        for field in &page.descriptor.settings {
            if let Some(value) = page.values.get_mut(&field.key) {
                ui.push_id((id, &field.key), |ui| {
                    if field.search.is_some() {
                        let state = self
                            .searches
                            .entry((extension_id.clone(), field.key.clone()))
                            .or_default();
                        values_changed |= search_setting(ui, field, value, state);
                    } else {
                        values_changed |= forms::setting_control_with_draft(
                            ui,
                            field,
                            value,
                            &extension_id,
                            &mut self.number_drafts,
                        );
                    }
                });
            }
        }
        forms::section(ui, "Doctor 自检");
        forms::doctor(ui, &page.doctor);
        if enabled_changed {
            prefs
                .edits
                .insert(SettingsEdit::ExtensionEnabled(extension_id.clone()));
        }
        if values_changed {
            prefs
                .edits
                .insert(SettingsEdit::ExtensionValues(extension_id));
        }
        enabled_changed || values_changed
    }
}
