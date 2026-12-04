use super::*;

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
        let mut changed = forms::boolean(ui, "启用扩展", &mut page.enabled);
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
                        changed |= forms::search_setting(ui, field, value, state);
                    } else {
                        changed |= forms::setting_control_with_draft(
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
        changed
    }

    pub(in crate::app) fn take_due_searches(
        &mut self,
        prefs: &AppPreferences,
        now: Instant,
    ) -> Vec<forms::SearchRequest> {
        let mut requests = Vec::new();
        for ((extension_id, setting_key), state) in &mut self.searches {
            let Some(page) = prefs
                .pages
                .iter()
                .find(|page| page.descriptor.id == *extension_id)
            else {
                continue;
            };
            let Some(search) = page
                .descriptor
                .settings
                .iter()
                .find(|field| field.key == *setting_key)
                .and_then(|field| field.search.as_ref())
            else {
                continue;
            };
            let Some(started) = state.pending_since else {
                continue;
            };
            if now.saturating_duration_since(started) < forms::SEARCH_DEBOUNCE
                || state.submitted_query.as_deref() == Some(state.query.as_str())
            {
                continue;
            }
            state.pending_since = None;
            state.error = None;
            state.results.clear();
            if state.query.trim().chars().count() < search.min_query_chars {
                state.searching = false;
                continue;
            }
            state.searching = true;
            state.submitted_query = Some(state.query.clone());
            requests.push(forms::SearchRequest {
                extension_id: extension_id.clone(),
                setting_key: setting_key.clone(),
                query: state.query.clone(),
            });
        }
        requests
    }

    pub(in crate::app) fn apply_search_result(
        &mut self,
        extension_id: &ExtensionId,
        setting_key: &str,
        query: &str,
        result: Result<Vec<crate::extension::SearchOption>, String>,
    ) {
        let Some(state) = self
            .searches
            .get_mut(&(extension_id.clone(), setting_key.to_owned()))
        else {
            return;
        };
        if state.query != query {
            return;
        }
        state.searching = false;
        state.pending_since = None;
        match result {
            Ok(results) => {
                state.error = None;
                state.results = results;
            }
            Err(error) => {
                state.results.clear();
                state.error = Some(error);
            }
        }
    }

    pub(in crate::app) fn has_searches_in_flight(&self) -> bool {
        self.searches.values().any(|state| state.searching)
    }

    pub(in crate::app) fn next_search_wake(&self) -> Option<Instant> {
        self.searches
            .values()
            .filter_map(|state| {
                state
                    .pending_since
                    .map(|started| started + forms::SEARCH_DEBOUNCE)
                    .or_else(|| {
                        state
                            .searching
                            .then(|| Instant::now() + std::time::Duration::from_millis(100))
                    })
            })
            .min()
    }
}
