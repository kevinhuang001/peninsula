use super::*;

impl SettingsView {
    pub(super) fn secrets(&mut self, ui: &mut egui::Ui) -> bool {
        let content_width = ui.available_width();
        ui.allocate_ui_with_layout(
            egui::vec2(content_width, 30.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if ui
                    .add(egui::Button::new("＋  新增 Secret").min_size(egui::vec2(112.0, 28.0)))
                    .clicked()
                {
                    self.secret_key.clear();
                    self.secret_value.clear();
                    self.secret_status.clear();
                    self.secret_revealed = false;
                    self.secret_dialog_open = true;
                }
            },
        );
        ui.add_space(8.0);
        let mut changed = false;
        if self.secret_keys.is_empty() {
            egui::Frame::new()
                .fill(ROW)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(9.0)
                .inner_margin(egui::Margin::symmetric(16, 22))
                .show(ui, |ui| {
                    ui.set_width(content_width - 32.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("◇")
                                .text_style(egui::TextStyle::Heading)
                                .color(accent_color(ui)),
                        );
                        ui.label(
                            egui::RichText::new("还没有保存的 Secret")
                                .text_style(egui::TextStyle::Body)
                                .strong()
                                .color(TEXT),
                        );
                        ui.label(
                            egui::RichText::new("添加 API 密钥、令牌或其他私密内容")
                                .text_style(egui::TextStyle::Small)
                                .color(SECONDARY_TEXT),
                        );
                    });
                });
        }
        let mut remove = None;
        for key in self.secret_keys.clone() {
            egui::Frame::new()
                .fill(ROW)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(9.0)
                .inner_margin(egui::Margin::symmetric(11, 8))
                .show(ui, |ui| {
                    ui.set_width(content_width - 22.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&key)
                                    .text_style(egui::TextStyle::Body)
                                    .strong()
                                    .color(TEXT),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&key);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("删除").clicked() {
                                remove = Some(key.clone());
                            }
                            if ui.small_button("编辑").clicked() {
                                self.secret_key = key.clone();
                                self.secret_value.clear();
                                self.secret_status.clear();
                                self.secret_revealed = false;
                                self.secret_dialog_open = true;
                            }
                        });
                    });
                });
            ui.add_space(5.0);
        }
        if let (Some(key), Some(store)) = (remove, &self.secret_store) {
            match store.delete(&key) {
                Ok(()) => {
                    self.secret_keys.retain(|entry| entry != &key);
                    self.persist_secret_index();
                    self.secret_status.clear();
                    changed = true;
                }
                Err(error) => self.secret_status = error.to_string(),
            }
        }
        changed
    }

    pub(super) fn secret_editor(&mut self, ui: &mut egui::Ui, panel: Rect) -> bool {
        let mut changed = false;
        let dialog = Rect::from_center_size(
            panel.center(),
            egui::vec2(panel.width().min(410.0), panel.height().min(310.0)),
        );
        ui.painter().rect_filled(panel, 9.0, PANEL);
        ui.painter().rect_filled(dialog, 12.0, PANEL);
        ui.painter().rect_stroke(
            dialog,
            12.0,
            Stroke::new(1.0_f32, BORDER),
            egui::StrokeKind::Inside,
        );
        let mut editor = child(ui, dialog.shrink(16.0), "secret-editor");
        editor.visuals_mut().extreme_bg_color = ROW;
        let ui = &mut editor;
        {
            let editing = self.secret_keys.contains(&self.secret_key);
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(if editing {
                        "编辑 Secret"
                    } else {
                        "新增 Secret"
                    })
                    .text_style(egui::TextStyle::Heading)
                    .strong()
                    .color(TEXT),
                );
                ui.add_space((ui.available_width() - 30.0).max(0.0));
                if ui.add(egui::Button::new("×").fill(PANEL)).clicked() {
                    self.secret_dialog_open = false;
                }
            });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("名称")
                    .text_style(egui::TextStyle::Small)
                    .strong(),
            );
            let name_response = ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(&mut self.secret_key)
                    .text_color(TEXT)
                    .hint_text("例如 OPENAI_API_KEY"),
            );
            crate::app::surfaces::settings::theme::focus_outline(ui, &name_response);
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("私密内容")
                    .text_style(egui::TextStyle::Small)
                    .strong(),
            );
            let value_response = ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(&mut self.secret_value)
                    .password(!self.secret_revealed)
                    .text_color(TEXT)
                    .hint_text(if editing {
                        "输入新内容以替换"
                    } else {
                        "输入密钥或令牌"
                    }),
            );
            crate::app::surfaces::settings::theme::focus_outline(ui, &value_response);
            ui.add_space(3.0);
            ui.checkbox(&mut self.secret_revealed, "显示内容");
            if !self.secret_status.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.secret_status);
            }
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 30.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if ui
                        .add(
                            egui::Button::new("保存 Secret")
                                .min_size(egui::vec2(100.0, 28.0))
                                .fill(accent_selected(ui)),
                        )
                        .clicked()
                    {
                        match self.save_secret() {
                            Ok(()) => {
                                changed = true;
                                self.secret_dialog_open = false;
                            }
                            Err(error) => self.secret_status = error,
                        }
                    }
                    if ui.add(egui::Button::new("取消").fill(ROW)).clicked() {
                        self.secret_dialog_open = false;
                    }
                },
            );
        }
        changed
    }

    pub(super) fn save_secret(&mut self) -> Result<(), String> {
        let key = self.secret_key.trim().to_owned();
        if key.is_empty() || self.secret_value.is_empty() {
            return Err("名称和内容都要填写".into());
        }
        let store = self.secret_store.as_ref().ok_or("秘密存储不可用")?;
        store
            .set(&key, &self.secret_value)
            .map_err(|error| error.to_string())?;
        if !self.secret_keys.contains(&key) {
            self.secret_keys.push(key.clone());
        }
        self.secret_keys.sort();
        self.persist_secret_index();
        self.secret_value.clear();
        self.secret_status.clear();
        Ok(())
    }

    pub(super) fn persist_secret_index(&self) {
        if let Some(path) = &self.secret_index_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(value) = serde_json::to_vec(&self.secret_keys) {
                let _ = std::fs::write(path, value);
            }
        }
    }
}
