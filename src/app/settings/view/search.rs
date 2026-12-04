use super::{AppPreferences, SettingsView, BORDER, ROW, SECONDARY_TEXT, TEXT};
use crate::contracts::{ExtensionId, SearchOption, SettingSchema, SettingValue};
use eframe::egui::{self, Color32, Stroke};
use std::time::{Duration, Instant};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(350);

#[derive(Clone, Debug, Default)]
pub(super) struct SearchFieldState {
    query: String,
    results: Vec<SearchOption>,
    error: Option<String>,
    searching: bool,
    pending_since: Option<Instant>,
    submitted_query: Option<String>,
}

#[derive(Clone, Debug)]
pub(in crate::app) struct SearchRequest {
    pub extension_id: ExtensionId,
    pub setting_key: String,
    pub query: String,
}

impl SettingsView {
    pub(in crate::app) fn take_due_searches(
        &mut self,
        prefs: &AppPreferences,
        now: Instant,
    ) -> Vec<SearchRequest> {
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
            if now.saturating_duration_since(started) < SEARCH_DEBOUNCE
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
            requests.push(SearchRequest {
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
        result: Result<Vec<SearchOption>, String>,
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
                    .map(|started| started + SEARCH_DEBOUNCE)
                    .or_else(|| {
                        state
                            .searching
                            .then(|| Instant::now() + Duration::from_millis(100))
                    })
            })
            .min()
    }
}

pub(super) fn search_setting(
    ui: &mut egui::Ui,
    field: &SettingSchema,
    value: &mut SettingValue,
    state: &mut SearchFieldState,
) -> bool {
    let Some(schema) = field.search.as_ref() else {
        return false;
    };
    let mut changed = false;
    egui::Frame::new()
        .fill(ROW)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(9.0)
        .inner_margin(egui::Margin::symmetric(10, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(1.0));
            ui.add_space(5.0);
            ui.label(
                egui::RichText::new(&field.description)
                    .text_style(egui::TextStyle::Body)
                    .strong()
                    .color(TEXT),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // Keep the left half of TextEdit's focused border inside the
                // scroll area's clip rectangle.
                ui.add_space(2.0);
                let width = (ui.available_width() - 55.0).max(80.0);
                let response = ui.add_sized(
                    [width, 25.0],
                    egui::TextEdit::singleline(&mut state.query)
                        .text_color(TEXT)
                        .hint_text(&schema.placeholder)
                        .char_limit(128),
                );
                if response.changed() {
                    state.pending_since = Some(Instant::now());
                    state.submitted_query = None;
                    state.results.clear();
                    state.error = None;
                }
                let pressed = ui.button("搜索").clicked();
                if pressed {
                    state.pending_since = Some(Instant::now() - SEARCH_DEBOUNCE);
                    state.submitted_query = None;
                }
            });
            if let SettingValue::Search(selected) = value {
                if let Some(option) = selected.clone() {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("已选择：{}", option.label))
                                .text_style(egui::TextStyle::Small)
                                .color(SECONDARY_TEXT),
                        )
                        .on_hover_text(if option.detail.is_empty() {
                            option.label.clone()
                        } else {
                            format!("{} · {}", option.label, option.detail)
                        });
                        if ui.small_button("清除").clicked() {
                            *selected = None;
                            changed = true;
                        }
                    });
                }
            }
            if state.searching {
                ui.label(
                    egui::RichText::new("正在搜索…")
                        .text_style(egui::TextStyle::Small)
                        .color(SECONDARY_TEXT),
                );
            } else if let Some(error) = &state.error {
                ui.label(
                    egui::RichText::new(error)
                        .text_style(egui::TextStyle::Small)
                        .color(Color32::LIGHT_RED),
                );
            } else if matches!(value, SettingValue::Search(None))
                && state.submitted_query.as_deref() == Some(state.query.as_str())
                && !state.searching
                && state.results.is_empty()
            {
                ui.label(
                    egui::RichText::new("没有找到匹配结果")
                        .text_style(egui::TextStyle::Small)
                        .color(SECONDARY_TEXT),
                );
            } else if state.pending_since.is_none()
                && !state.query.trim().is_empty()
                && state.query.trim().chars().count() < schema.min_query_chars
            {
                ui.label(
                    egui::RichText::new(format!("至少输入 {} 个字符", schema.min_query_chars))
                        .text_style(egui::TextStyle::Small)
                        .color(SECONDARY_TEXT),
                );
            }
            for option in state.results.clone() {
                let detail = if option.detail.is_empty() {
                    option.label.clone()
                } else {
                    format!("{} · {}", option.label, option.detail)
                };
                let selected =
                    matches!(value, SettingValue::Search(Some(current)) if current.id == option.id);
                if ui
                    .selectable_label(
                        selected,
                        egui::RichText::new(detail).text_style(egui::TextStyle::Small),
                    )
                    .clicked()
                {
                    *value = SettingValue::Search(Some(option));
                    state.results.clear();
                    state.submitted_query = None;
                    changed = true;
                }
            }
            ui.add_space(5.0);
        });
    changed
}
