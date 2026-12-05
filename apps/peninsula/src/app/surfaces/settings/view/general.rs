use super::super::theme::{focus_outline, ACCENT_PRESETS, BORDER, PANEL, ROW, TEXT};
use super::{child, forms, AppPreferences, SettingsView};
use eframe::egui::{self, Color32, Rect, Sense, Stroke};
use peninsula_ui::theme::typography::TextScale;
use std::{
    sync::mpsc::{self, TryRecvError},
    time::{Duration, Instant},
};

impl SettingsView {
    pub(super) fn general(&mut self, ui: &mut egui::Ui, prefs: &mut AppPreferences) -> bool {
        self.startup.show(ui);
        let mut changed = general_accent(ui, prefs);
        changed |= general_text_scale(ui, prefs);
        let Some(store) = self.secret_store.as_ref() else {
            return changed;
        };
        let encrypted = store.is_encrypted();
        let mut enabled = encrypted;
        if forms::boolean(ui, "加密保存 Secret", &mut enabled) {
            self.encryption_dialog = Some(enabled);
            self.encryption_password.clear();
            self.encryption_confirmation.clear();
            self.encryption_error_at = None;
            self.encryption_failed = false;
        }
        changed
    }

    pub(super) fn encryption_editor(&mut self, ui: &mut egui::Ui, panel: Rect) {
        let Some(enable) = self.encryption_dialog else {
            return;
        };
        let Some(store) = self.secret_store.clone() else {
            return;
        };
        let mut card = Rect::from_center_size(
            panel.center(),
            egui::vec2(panel.width().min(360.0), panel.height().min(190.0)),
        );
        let error_progress = self.encryption_error_at.map(|start| {
            (Instant::now().duration_since(start).as_secs_f32() / 0.6).clamp(0.0, 1.0)
        });
        if let Some(progress) = error_progress {
            if progress >= 1.0 {
                self.encryption_error_at = None;
            } else {
                let elapsed = Instant::now()
                    .duration_since(self.encryption_error_at.unwrap())
                    .as_secs_f32();
                card = card.translate(egui::vec2(
                    (1.0 - progress) * 9.0 * (elapsed * 42.0).sin(),
                    0.0,
                ));
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
        }
        let error_active = self.encryption_failed;
        let _ = ui.interact(
            panel,
            egui::Id::new("encryption-overlay-blocker"),
            Sense::click(),
        );
        ui.painter().rect_filled(panel, 9.0, PANEL);
        ui.painter().rect_filled(card, 12.0, ROW);
        ui.painter().rect_stroke(
            card,
            12.0,
            Stroke::new(1.0_f32, BORDER),
            egui::StrokeKind::Inside,
        );
        let mut editor = child(ui, card.shrink(14.0), "secret-encryption-editor");
        editor.visuals_mut().extreme_bg_color = ROW;
        editor.label(
            egui::RichText::new(if enable {
                "设置加密密码"
            } else {
                "关闭 Secret 加密"
            })
            .text_style(egui::TextStyle::Heading)
            .strong()
            .color(TEXT),
        );
        editor.add_space(8.0);
        let input_stroke = if error_active {
            Stroke::new(2.5_f32, Color32::from_rgb(194, 103, 109))
        } else {
            Stroke::NONE
        };
        let password_response = editor.add_sized(
            [editor.available_width(), 28.0],
            egui::TextEdit::singleline(&mut self.encryption_password)
                .password(true)
                .text_color(TEXT)
                .hint_text(if enable { "密码" } else { "当前密码" }),
        );
        if password_response.changed() {
            self.encryption_failed = false;
            self.encryption_error_at = None;
        }
        if !error_active {
            focus_outline(&editor, &password_response);
        }
        if error_active {
            editor.painter().rect_stroke(
                password_response.rect.expand(1.5),
                7.0,
                input_stroke,
                egui::StrokeKind::Inside,
            );
        }
        if enable {
            editor.add_space(7.0);
            let confirmation_response = editor.add_sized(
                [editor.available_width(), 28.0],
                egui::TextEdit::singleline(&mut self.encryption_confirmation)
                    .password(true)
                    .text_color(TEXT)
                    .hint_text("确认密码"),
            );
            if confirmation_response.changed() {
                self.encryption_failed = false;
                self.encryption_error_at = None;
            }
            if !error_active {
                focus_outline(&editor, &confirmation_response);
            }
            if error_active {
                editor.painter().rect_stroke(
                    confirmation_response.rect.expand(1.5),
                    7.0,
                    input_stroke,
                    egui::StrokeKind::Inside,
                );
            }
        }
        editor.add_space(9.0);
        editor.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let accent = peninsula_ui::theme::palette::accent_tokens(ui.ctx());
            let confirm = ui.add_enabled(
                !self.encryption_in_progress,
                egui::Button::new(
                    egui::RichText::new(if self.encryption_in_progress {
                        ""
                    } else if enable {
                        "确认"
                    } else {
                        "解密"
                    })
                    .color(accent.on_accent),
                )
                .fill(accent.accent)
                .min_size(egui::vec2(52.0, 26.0)),
            );
            if self.encryption_in_progress {
                let mut spinner = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("encryption-spinner")
                        .max_rect(confirm.rect),
                );
                spinner.centered_and_justified(|ui| {
                    ui.add(egui::Spinner::new().size(15.0));
                });
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            if confirm.clicked() {
                if enable && self.encryption_password != self.encryption_confirmation {
                    self.encryption_failed = true;
                    self.encryption_error_at = Some(Instant::now());
                } else {
                    self.encryption_failed = false;
                    self.encryption_error_at = None;
                    let password = self.encryption_password.clone();
                    let store = store.clone();
                    let (sender, receiver) = mpsc::channel();
                    self.encryption_task = Some(receiver);
                    self.encryption_in_progress = true;
                    std::thread::spawn(move || {
                        let result = if enable {
                            store.enable_encryption(&password)
                        } else {
                            store.disable_encryption(&password)
                        }
                        .map_err(|error| error.to_string());
                        let _ = sender.send(result);
                    });
                }
            }
            if ui
                .add_enabled(!self.encryption_in_progress, egui::Button::new("取消"))
                .clicked()
            {
                self.encryption_dialog = None;
                self.encryption_password.clear();
                self.encryption_confirmation.clear();
                self.encryption_error_at = None;
                self.encryption_failed = false;
            }
        });
    }

    pub(super) fn poll_encryption(&mut self) {
        let Some(receiver) = self.encryption_task.as_ref() else {
            return;
        };
        let result = receiver.try_recv();
        match result {
            Ok(Ok(())) => {
                self.encryption_task = None;
                self.encryption_in_progress = false;
                self.encryption_dialog = None;
                self.encryption_password.clear();
                self.encryption_confirmation.clear();
                self.encryption_error_at = None;
                self.encryption_failed = false;
            }
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                self.encryption_task = None;
                self.encryption_in_progress = false;
                self.encryption_error_at = Some(Instant::now());
                self.encryption_failed = true;
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

fn general_text_scale(ui: &mut egui::Ui, prefs: &mut AppPreferences) -> bool {
    forms::row(ui, "整体文字大小", |ui| {
        let mut changed = false;
        egui::ComboBox::from_id_salt("global-text-scale")
            .width(ui.available_width())
            .selected_text(prefs.text_scale.label())
            .show_ui(ui, |ui| {
                for preset in TextScale::ALL {
                    changed |= ui
                        .selectable_value(&mut prefs.text_scale, preset, preset.label())
                        .changed();
                }
            });
        changed
    })
}

fn general_accent(ui: &mut egui::Ui, prefs: &mut AppPreferences) -> bool {
    forms::row(ui, "强调色", |ui| {
        let mut changed = false;
        let colors = ACCENT_PRESETS;
        let selected = colors
            .iter()
            .find(|(_, color)| *color == prefs.accent_color)
            .map_or("自定义", |(name, _)| *name);
        egui::ComboBox::from_id_salt("accent-preset")
            .width(ui.available_width())
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for (name, color) in colors {
                    changed |= ui
                        .selectable_value(&mut prefs.accent_color, color, name)
                        .changed();
                }
            });
        changed
    })
}
