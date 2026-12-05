use super::{
    components::{
        form_surface, form_width, left_aligned_label, runtime_row, section_title, switch,
    },
    DataSourceView, SourceCommand, SourceEdit,
};
use eframe::egui::{self, Align, Layout, Vec2};
use peninsula_core::datasource::{self, InputType, SourceSnapshot};
use serde_json::Value;
use std::time::Duration;

impl DataSourceView {
    pub(super) fn inputs_form(
        &mut self,
        ui: &mut egui::Ui,
        source: &SourceSnapshot,
        edit: &mut SourceEdit<'_>,
    ) {
        let secret_hint = if source
            .input_schema
            .values()
            .any(|schema| schema.kind == InputType::String)
        {
            "字符串参数可使用 $secret$ 引用「秘密」中的 Secret"
        } else {
            ""
        };
        section_title(ui, "参数", secret_hint);
        if source.input_schema.is_empty() {
            ui.label("此数据源没有用户参数。");
            return;
        }
        // One panel for all parameter rows; no nested per-input cards.
        form_surface(ui).show(ui, |ui| {
            ui.set_width(form_width(ui));
            for (index, (key, schema)) in source.input_schema.iter().enumerate() {
                let current = source
                    .inputs
                    .get(key)
                    .cloned()
                    .or_else(|| schema.default.clone())
                    .unwrap_or(Value::Null);
                let draft_id = format!("{}::{key}", source.id);
                let mut input_update = None;
                let mut invalid_number = false;
                let inner_width = ui.available_width().max(1.0);
                let mut control = |ui: &mut egui::Ui| match schema.kind {
                    InputType::Boolean => {
                        let mut value = current.as_bool().unwrap_or(false);
                        if switch(ui, &mut value, "开启") {
                            input_update = Some(Value::Bool(value));
                        }
                    }
                    InputType::Enum => {
                        let mut value = current.as_str().unwrap_or("").to_owned();
                        egui::ComboBox::from_id_salt((&source.id, key))
                            .width(210.0)
                            .selected_text(if value.is_empty() {
                                "选择…"
                            } else {
                                &value
                            })
                            .show_ui(ui, |ui| {
                                for option in &schema.options {
                                    ui.selectable_value(&mut value, option.clone(), option);
                                }
                            });
                        if value != current.as_str().unwrap_or("") {
                            input_update = Some(Value::String(value));
                        }
                    }
                    InputType::String
                    | InputType::Number
                    | InputType::Integer
                    | InputType::Duration => {
                        let initial = match schema.kind {
                            InputType::String | InputType::Duration => {
                                current.as_str().map(str::to_owned).unwrap_or_default()
                            }
                            _ => current
                                .as_number()
                                .map(ToString::to_string)
                                .unwrap_or_default(),
                        };
                        let draft = self
                            .text_drafts
                            .entry(draft_id.clone())
                            .or_insert_with(|| initial.clone());
                        let response = ui.add_sized(
                            [ui.available_width().clamp(20.0, 212.0), 28.0],
                            egui::TextEdit::singleline(draft)
                                .frame(false)
                                .horizontal_align(Align::RIGHT),
                        );
                        let response = if schema.kind == InputType::String {
                            response.on_hover_text("可填明文，或用 $名称$ 引用「秘密」条目")
                        } else {
                            response
                        };
                        let commit = response.lost_focus()
                            || (response.has_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                        if (response.changed() || commit) && draft != &initial {
                            let parsed = match schema.kind {
                                InputType::String => Some(Value::String(draft.clone())),
                                InputType::Number => draft
                                    .parse::<f64>()
                                    .ok()
                                    .filter(|value| value.is_finite())
                                    .map(Value::from),
                                InputType::Integer => draft.parse::<i64>().ok().map(Value::from),
                                InputType::Duration
                                    if datasource::parse_duration(draft).is_ok() =>
                                {
                                    Some(Value::String(draft.clone()))
                                }
                                _ => None,
                            };
                            if schema.required && draft.trim().is_empty() {
                                invalid_number = commit;
                            } else if let Some(value) = parsed {
                                input_update = Some(value);
                            } else {
                                invalid_number = commit;
                            }
                        }
                    }
                };
                if inner_width < 410.0 {
                    ui.label(egui::RichText::new(&schema.label).strong());
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner_width, 30.0),
                        Layout::right_to_left(Align::Center),
                        &mut control,
                    );
                } else {
                    ui.horizontal(|ui| {
                        let label_width = (inner_width - 240.0).max(1.0);
                        left_aligned_label(ui, &schema.label, label_width);
                        ui.allocate_ui_with_layout(
                            Vec2::new(224.0, 28.0),
                            Layout::right_to_left(Align::Center),
                            &mut control,
                        );
                    });
                }
                if !schema.description.is_empty() {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&schema.description).small().weak())
                            .truncate(),
                    )
                    .on_hover_text(&schema.description);
                }
                if let Some(value) = input_update {
                    self.set_source_status(
                        &source.id,
                        edit(SourceCommand::SetInput(&source.id, key, value)),
                    );
                }
                if invalid_number {
                    self.set_source_error(
                        &source.id,
                        format!("{} 的格式或范围无效。", schema.label),
                    );
                }
                if index + 1 < source.input_schema.len() {
                    ui.separator();
                }
            }
        });
    }

    pub(super) fn runtime_settings(
        &mut self,
        ui: &mut egui::Ui,
        source: &SourceSnapshot,
        edit: &mut SourceEdit<'_>,
    ) {
        section_title(ui, "运行设置", "");
        // Runtime settings used to have no background at all. Match the
        // single-surface metrics/parameters sections.
        form_surface(ui).show(ui, |ui| {
            ui.set_width(form_width(ui));
            self.duration_setting(
                ui,
                source,
                edit,
                "refresh",
                "自动刷新间隔",
                source.refresh_interval_ms,
                Duration::from_secs(30),
                Duration::from_secs(24 * 60 * 60),
            );
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn duration_setting(
        &mut self,
        ui: &mut egui::Ui,
        source: &SourceSnapshot,
        edit: &mut SourceEdit<'_>,
        key: &str,
        label: &str,
        current_ms: u64,
        min: Duration,
        max: Duration,
    ) {
        let draft_key = format!("{}::{key}", source.id);
        let draft = self
            .runtime_drafts
            .entry(draft_key.clone())
            .or_insert_with(|| current_ms.div_ceil(60_000).to_string());
        let mut changed = false;
        runtime_row(ui, label, |ui| {
            ui.horizontal(|ui| {
                ui.label("分钟");
                changed = ui
                    .add_sized(
                        [72.0, 26.0],
                        egui::TextEdit::singleline(draft)
                            .frame(false)
                            .desired_width(72.0)
                            .horizontal_align(Align::RIGHT),
                    )
                    .changed();
            });
        });
        if changed {
            if let Some(minutes) = draft.trim().parse::<u64>().ok().filter(|value| *value > 0) {
                if let Some(seconds) = minutes.checked_mul(60) {
                    let interval = Duration::from_secs(seconds);
                    if interval >= min && interval <= max {
                        let result = edit(SourceCommand::SetInterval(&source.id, interval));
                        self.set_source_status(&source.id, result);
                    }
                }
            }
        }
    }
}
