use crate::app::capsule;
use crate::app::capsule::layout as capsule_layout;
use crate::app::IslandApp;
use crate::app::WINDOW_TOP_PADDING;
use eframe::egui;
use peninsula_contracts::mascot::{MascotMotion, MotionPolicy};
use peninsula_core::mascot::UnlockMascotState;
use peninsula_sdk::security::secrets::{SecretStore, SecretsError};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

pub(in crate::app) const WIDTH: f32 = 270.0;
const TYPING_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(in crate::app) struct UnlockView {
    password: String,
    task: Option<Receiver<Result<(), SecretsError>>>,
    focused_once: bool,
    last_edit: Option<Instant>,
    failed: Option<Instant>,
    success_at: Option<Instant>,
}

impl UnlockView {
    pub(in crate::app) fn visible(&self, locked: bool) -> bool {
        locked || self.task.is_some()
    }

    pub(in crate::app) fn handoff(
        &self,
        now: Instant,
        policy: MotionPolicy,
    ) -> Option<UnlockHandoff> {
        self.success_at.map(|start| {
            let duration = match policy {
                MotionPolicy::Full => Duration::from_millis(440),
                MotionPolicy::Reduced => Duration::from_millis(200),
                MotionPolicy::Off => Duration::ZERO,
            };
            let amount = if duration.is_zero() {
                1.0
            } else {
                (now.saturating_duration_since(start).as_secs_f32() / duration.as_secs_f32())
                    .min(1.0)
            };
            UnlockHandoff { amount }
        })
    }

    fn mascot_state(&self, focused: bool, now: Instant) -> UnlockMascotState {
        if self.task.is_some() {
            UnlockMascotState::Verifying
        } else if self.failed.is_some() {
            UnlockMascotState::Failed
        } else if focused {
            if self
                .last_edit
                .is_some_and(|last| now < last + TYPING_TIMEOUT)
            {
                UnlockMascotState::Typing
            } else {
                UnlockMascotState::Attentive
            }
        } else {
            UnlockMascotState::Idle
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::app) struct UnlockHandoff {
    amount: f32,
}

impl UnlockHandoff {
    pub(in crate::app) fn finished(self) -> bool {
        self.amount >= 1.0
    }

    pub(in crate::app) fn width(self, capsule_width: f32) -> f32 {
        egui::lerp(WIDTH..=capsule_width, self.travel())
    }

    pub(in crate::app) fn travel(self) -> f32 {
        ease(self.amount)
    }

    pub(in crate::app) fn status_opacity(self) -> f32 {
        1.0 - ease((self.amount - 0.12) / 0.55)
    }

    pub(in crate::app) fn items_opacity(self) -> f32 {
        ease((self.amount - 0.24) / 0.76)
    }
}

fn ease(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

pub(in crate::app) fn mascot_rect(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_center_size(
        rect.left_center() + egui::vec2(27.0, 0.0),
        egui::vec2(
            peninsula_core::mascot::SLOT_WIDTH - 6.0,
            capsule_layout::CHIP_HEIGHT,
        ),
    )
}

impl IslandApp {
    pub(in crate::app) fn mascot_policy(&self) -> MotionPolicy {
        match self.preferences.mascot_motion.as_str() {
            "Off" => MotionPolicy::Off,
            "Reduced" => MotionPolicy::Reduced,
            _ => MotionPolicy::Full,
        }
    }

    pub(in crate::app) fn poll_unlock_task(&mut self, context: &egui::Context, now: Instant) {
        let Some(receiver) = &self.unlock.task else {
            return;
        };
        let failed = match receiver.try_recv() {
            Ok(Ok(())) => {
                self.unlock.password.clear();
                self.unlock.success_at = Some(now);
                false
            }
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => true,
            Err(TryRecvError::Empty) => return,
        };
        self.unlock.task = None;
        self.unlock.failed = failed.then_some(now);
        if failed {
            self.unlock.focused_once = false;
        }
        context.request_repaint();
    }

    pub(in crate::app) fn show_unlock_capsule(&mut self, context: &egui::Context, now: Instant) {
        let policy = self.mascot_policy();
        let state = &mut self.unlock;
        let height = capsule_layout::CAPSULE_HEIGHT;
        let verifying = state.task.is_some();
        let editable = !verifying;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(context, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(WINDOW_TOP_PADDING);
                    let (base, _) =
                        ui.allocate_exact_size(egui::vec2(WIDTH, height), egui::Sense::hover());
                    let mut rect = base;
                    if let Some(start) = state.failed {
                        let elapsed = now.saturating_duration_since(start);
                        let duration = MascotMotion::Error.duration();
                        if elapsed >= duration {
                            state.failed = None;
                        } else {
                            context.request_repaint_after(duration - elapsed);
                            let magnitude = match policy {
                                MotionPolicy::Full => 9.0,
                                MotionPolicy::Reduced => 2.5,
                                MotionPolicy::Off => 0.0,
                            };
                            if magnitude > 0.0 {
                                let seconds = elapsed.as_secs_f32();
                                let decay = (1.0 - seconds / duration.as_secs_f32()).powi(3);
                                rect = base.translate(egui::vec2(
                                    magnitude * decay * (seconds * 42.0).sin(),
                                    0.0,
                                ));
                            }
                        }
                    }
                    capsule::paint_shell(ui, rect, 0.0, false);
                    let input_rect = egui::Rect::from_center_size(
                        rect.center() + egui::vec2(-16.0, 0.0),
                        egui::vec2(130.0, 24.0),
                    );
                    ui.painter()
                        .rect_filled(input_rect, 5.0, ui.visuals().extreme_bg_color);
                    let response = ui.put(
                        input_rect,
                        egui::TextEdit::singleline(&mut state.password)
                            .id_salt("vault-password")
                            .password(true)
                            .interactive(editable)
                            .font(egui::FontId::proportional(12.0))
                            .frame(false)
                            .hint_text("输入密码解锁"),
                    );
                    if !state.focused_once {
                        state.focused_once = true;
                        response.request_focus();
                    }
                    if response.changed() {
                        state.failed = None;
                        state.last_edit = Some(now);
                    }
                    if state.failed.is_some() {
                        // No text beyond the capsule: red border, shake and Mascot
                        // expression are enough to convey failed verification.
                        ui.painter().rect_stroke(
                            input_rect.expand(1.5),
                            6.0,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(228, 118, 125)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let confirm = egui::Rect::from_center_size(
                        rect.center() + egui::vec2(79.0, 0.0),
                        egui::vec2(50.0, 22.0),
                    );
                    let mut controls = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt("vault-confirm")
                            .max_rect(confirm),
                    );
                    if !editable {
                        controls.disable();
                    }
                    let accent = peninsula_ui::theme::palette::accent_tokens(context);
                    let button = controls.put(
                        confirm,
                        egui::Button::new(
                            egui::RichText::new(if verifying { "验证中" } else { "确认" })
                                .size(12.0)
                                .color(accent.on_accent),
                        )
                        .fill(accent.accent),
                    );
                    let enter = (response.has_focus() || response.lost_focus())
                        && context.input(|input| input.key_pressed(egui::Key::Enter));
                    if editable && (button.clicked() || enter) {
                        state.task = Some(submit(
                            self.runtime.secret_store.clone(),
                            state.password.clone(),
                            context.clone(),
                        ));
                        state.failed = None;
                        context.request_repaint();
                    }

                    if self.preferences.mascot_enabled
                        && ui.is_rect_visible(rect)
                        && !context.input(|input| input.viewport().minimized.unwrap_or(false))
                    {
                        let mascot_state = state.mascot_state(response.has_focus(), now);
                        if let Some(delay) =
                            self.runtime.mascot.update_unlock(mascot_state, now, policy)
                        {
                            context.request_repaint_after(delay);
                        }
                        if let Some(edit) = state
                            .last_edit
                            .filter(|_| mascot_state == UnlockMascotState::Typing)
                        {
                            context.request_repaint_after(
                                (edit + TYPING_TIMEOUT).saturating_duration_since(now),
                            );
                        }
                        let _ = peninsula_ui::renderer::show_capsule(
                            ui,
                            mascot_rect(rect),
                            &peninsula_contracts::ExtensionId::builtin(
                                peninsula_core::mascot::MASCOT_SLOT_ID,
                            ),
                            &self.runtime.mascot.node(),
                            &self.icons,
                            1.0,
                        );
                    }
                });
            });
    }
}

fn submit(
    store: SecretStore,
    password: String,
    context: egui::Context,
) -> Receiver<Result<(), SecretsError>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(store.unlock(&password));
        context.request_repaint();
    });
    receiver
}

#[cfg(test)]
mod tests;
