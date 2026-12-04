mod runtime;

use super::capsule;
use super::window::WindowInput;
use super::IslandApp;
use super::WINDOW_TOP_PADDING;
use crate::app::capsule::layout as capsule_layout;
use crate::app::surfaces::dashboard;
use crate::app::surfaces::datasource;
use crate::app::surfaces::notifications::NotificationFrame;
use crate::app::surfaces::unlock;
use crate::app::widgets::layout::{empty_widget_view, WidgetFrame};
use eframe::egui;
use peninsula_contracts::mascot::MotionPolicy;
use peninsula_contracts::{CapsuleView, Prompt, WidgetView};
use peninsula_core::mascot::{UnlockMascotState, MASCOT_SLOT_ID};
use std::{sync::Arc, time::Instant};

impl eframe::App for IslandApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        // The alignment inspector is a developer overlay.
        #[cfg(debug_assertions)]
        context.style_mut(|style| style.debug.show_unaligned = false);
        peninsula_ui::theme::typography::Typography::install(context, self.preferences.text_scale);
        let now = Instant::now();
        self.poll_unlock_task(context, now);
        if self.unlock.visible(self.runtime.secret_store.is_locked()) {
            self.update_viewport_size(context, unlock::WIDTH);
            self.show_unlock_capsule(context, now);
            return;
        }

        let unlock_handoff = self.unlock.handoff(now, MotionPolicy::Full);
        let handoff = unlock_handoff.filter(|handoff| !handoff.finished());
        if unlock_handoff.is_some() && handoff.is_none() {
            self.unlock = Default::default();
        }

        self.update_datasources(context, now);
        let surface_limit = self.surface_limit();
        self.configure_window(frame, now);
        self.update_extensions(context, now);
        if self.surfaces.settings_open {
            if let Some(id) = self.surfaces.settings_view.selected_extension() {
                self.preferences
                    .refresh_status(&self.runtime.extensions, id);
            }
        }
        let notifications = self.update_notifications(context, now, unlock_handoff.is_some());
        let alert_visible = notifications.alert.is_some();

        let widget = self.prepare_widget(context, now, surface_limit);
        let pointer = context.input(|input| input.pointer.hover_pos());
        self.defer_collapse_after_page_shrink(context, frame, pointer, &widget, alert_visible, now);
        self.update_expanded_width(context, widget.width, surface_limit[0], alert_visible);

        let (active_prompt, available_views) = self.capsule_views(
            context,
            now,
            alert_visible,
            unlock_handoff.is_some(),
            handoff.is_some(),
        );
        let mut capsule_views = capsule_layout::measure_views(
            context,
            available_views.iter().map(Arc::as_ref).filter(|view| {
                active_prompt.is_some()
                    || self.preferences.is_enabled(&view.id)
                    || (self.preferences.mascot_enabled && view.id.as_str() == MASCOT_SLOT_ID)
            }),
            &self.icons,
            self.preferences.capsule_text_size,
        );
        if let Some(prompt) = active_prompt {
            for view in &mut capsule_views {
                view.exclusive = true;
                view.prompt = Some(prompt.clone());
            }
        }
        let capsule_width = capsule_layout::width(&self.preferences, &capsule_views);
        self.update_viewport_size(
            context,
            capsule_width
                .max(widget.width)
                .max(self.capsule_state.state.width.value),
        );
        if let Some(unlock) = unlock_handoff {
            self.capsule_state
                .state
                .begin_unlock_transition(unlock.width(capsule_width));
            if handoff.is_none() {
                context.request_repaint();
            }
        } else {
            self.capsule_state.state.set_capsule_width(capsule_width);
        }
        let dt = context.input(|input| input.unstable_dt).clamp(0.0, 0.1);
        let (pill_width, progress) = self.capsule_state.state.advance(dt);
        self.update_widget_height(context, &widget, dt);
        let fallback = widget.view.is_none().then(empty_widget_view);
        let widget_view = widget.view.as_deref().or(fallback.as_ref()).unwrap();

        let page_before_input = self.capsule_state.active_widget.clone();
        let (rect, response) = self.render_capsule(
            context,
            CapsuleFrame {
                handoff,
                pill_width,
                capsule_width,
                progress,
                views: &capsule_views,
                notifications: &notifications,
                widget: &widget,
                widget_view,
            },
        );
        let datasource_changed = self.show_datasource_window(context);
        let drag_started = response
            .as_ref()
            .is_some_and(|response| response.drag_started);
        if let Some(mut response) = response {
            response.settings_changed |= datasource_changed;
            self.apply_capsule_response(
                context,
                response,
                &notifications,
                &widget,
                surface_limit[0],
                now,
            );
        } else if datasource_changed {
            self.apply_preferences(context);
        }
        self.finish_settings_frame(context, now);
        let dragging = self.finish_window_input(
            context,
            frame,
            WindowInput {
                now,
                dt,
                pointer,
                rect: Some(rect),
                drag_started,
                alert_visible,
                handoff_active: handoff.is_some(),
                page_before_input: &page_before_input,
                widget_ids: &widget.ids,
                widget_view,
            },
        );
        if self.surfaces.dashboard_open {
            self.show_dashboard(context, &widget.ids, now);
        }
        self.request_next_frame(context, now, dragging, handoff.is_some());
    }
}

struct CapsuleFrame<'a> {
    handoff: Option<unlock::UnlockHandoff>,
    pill_width: f32,
    capsule_width: f32,
    progress: f32,
    views: &'a [capsule_layout::CapsuleItem<'a>],
    notifications: &'a NotificationFrame,
    widget: &'a WidgetFrame,
    widget_view: &'a WidgetView,
}

impl IslandApp {
    fn update_expanded_width(
        &mut self,
        context: &egui::Context,
        widget_width: f32,
        width_limit: f32,
        alert_visible: bool,
    ) {
        let width = if self.surfaces.settings_open {
            self.surfaces
                .settings_view
                .width(context, &self.preferences)
                .min(width_limit)
        } else {
            widget_width
        };
        if !alert_visible {
            if self.capsule_state.state.expanded
                && self
                    .capsule_state
                    .last_expanded_width
                    .is_some_and(|previous| previous != width)
            {
                self.capsule_state.state.retarget_expanded_width(width);
            } else {
                self.capsule_state.state.set_expanded_width(width);
            }
            self.capsule_state.last_expanded_width = Some(width);
        }
    }

    fn capsule_views(
        &mut self,
        context: &egui::Context,
        now: Instant,
        alert_visible: bool,
        unlock_active: bool,
        handoff_active: bool,
    ) -> (Option<Prompt>, Vec<Arc<CapsuleView>>) {
        self.runtime
            .extensions
            .set_motion_policy(MotionPolicy::Full);
        let active_prompt = self.runtime.extensions.active_prompt(
            now,
            !self.capsule_state.state.expanded
                && !self.surfaces.settings_open
                && !alert_visible
                && !unlock_active,
        );
        let active_prompt = active_prompt.filter(|_| !unlock_active);
        let prompt_active = active_prompt.is_some();
        let mut available_views = active_prompt.as_ref().map_or_else(
            || self.runtime.extensions.capsule_views(now),
            |prompt| vec![Arc::new(prompt.capsule_view())],
        );
        if !prompt_active {
            available_views.extend(
                self.runtime
                    .datasources
                    .capsule_views()
                    .into_iter()
                    .map(Arc::new),
            );
        }
        let sources = self.runtime.extensions.mascot_sources();
        let mascot_visible = self.preferences.mascot_enabled
            && !self.capsule_state.state.expanded
            && !prompt_active
            && !context.input(|input| input.viewport().minimized.unwrap_or(false));
        let mascot_policy = self.mascot_policy();
        let mascot_delay = if handoff_active && mascot_visible {
            self.runtime
                .mascot
                .update_unlock(UnlockMascotState::Succeeded, now, mascot_policy)
        } else {
            self.runtime
                .mascot
                .update(&sources, mascot_visible, now, mascot_policy)
        };
        if let Some(delay) = mascot_delay {
            context.request_repaint_after(delay);
        }
        if self.preferences.mascot_enabled && !prompt_active {
            available_views.insert(0, Arc::new(self.runtime.mascot.capsule_slot()));
        }
        (active_prompt, available_views)
    }

    fn update_widget_height(&mut self, context: &egui::Context, widget: &WidgetFrame, dt: f32) {
        self.capsule_state.widget_height.target(
            if let Some((_, surface)) = &self.surfaces.alert_surface {
                surface
                    .extra_height(context, &self.icons)
                    .min(widget.limit[1])
            } else if self.capsule_state.state.hides_widget() {
                0.0
            } else if self.surfaces.settings_open {
                self.surfaces
                    .settings_view
                    .extra_height(context, &self.preferences)
                    .min(widget.limit[1])
            } else {
                widget.height
            },
        );
        self.capsule_state.widget_height.step(dt);
    }

    fn render_capsule(
        &mut self,
        context: &egui::Context,
        frame: CapsuleFrame<'_>,
    ) -> (egui::Rect, Option<capsule::CapsuleResponse>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(context, |ui| {
                ui.set_min_size(self.window_state.window_size);
                ui.vertical_centered(|ui| {
                    ui.add_space(WINDOW_TOP_PADDING);
                    let width = frame.pill_width.min(self.window_state.window_size.x);
                    if let Some(handoff) = frame.handoff {
                        let rect = capsule::show_unlock_handoff(
                            ui,
                            width,
                            frame.capsule_width.min(self.window_state.window_size.x),
                            handoff,
                            &self.preferences,
                            frame.views,
                            &self.icons,
                        );
                        return (rect, None);
                    }
                    let widget = frame.widget;
                    let response = capsule::show(
                        ui,
                        context,
                        width,
                        frame.progress,
                        self.capsule_state
                            .widget_height
                            .value
                            .clamp(0.0, widget.limit[1]),
                        capsule::CapsuleWidgets {
                            preferences: &mut self.preferences,
                            capsule_views: frame.views,
                            settings_open: self.surfaces.settings_open,
                            datasource_open: self.surfaces.datasource_open,
                            settings_view: &mut self.surfaces.settings_view,
                            active_widget: &mut self.capsule_state.active_widget,
                            widget_ids: &widget.ids,
                            widget_titles: &widget.titles,
                            widget_title: &widget.title,
                            widget_view: frame.widget_view,
                            widget_body_limit: capsule::body_size(
                                widget.width,
                                widget.content_height,
                            ),
                            alert_view: self
                                .surfaces
                                .alert_surface
                                .as_ref()
                                .map(|(_, surface)| surface),
                            pinned: self.capsule_state.state.is_pinned(),
                            icons: &self.icons,
                            notification: frame.notifications.alert.as_ref(),
                            do_not_disturb: frame.notifications.do_not_disturb,
                        },
                    );
                    (response.rect, Some(response))
                })
                .inner
            })
            .inner
    }

    fn show_datasource_window(&mut self, context: &egui::Context) -> bool {
        // The data-source manager is a separate OS viewport. Its UI and
        // import chooser never enlarge the capsule or block its layout.
        let datasource_screen = self.screen_size();
        if self.surfaces.datasource_open {
            let (close, changed) = datasource::show_window(
                context,
                &mut self.surfaces.datasource_view,
                &mut self.runtime.datasources,
                &mut self.preferences,
                datasource_screen,
            );
            if close {
                self.surfaces.datasource_open = false;
                context.request_repaint();
            }
            changed
        } else {
            false
        }
    }

    fn apply_capsule_response(
        &mut self,
        context: &egui::Context,
        response: capsule::CapsuleResponse,
        notifications: &NotificationFrame,
        widget: &WidgetFrame,
        width_limit: f32,
        now: Instant,
    ) {
        if let (Some(interaction), Some(notification)) =
            (response.alert_interaction, notifications.alert.as_ref())
        {
            self.handle_alert_interaction(interaction, notification);
        }
        if response.dashboard_requested {
            self.surfaces.dashboard_open = true;
            context.send_viewport_cmd_to(dashboard::viewport_id(), egui::ViewportCommand::Focus);
        }
        if response.pin_toggled {
            self.capsule_state.state.toggle_pin();
            context.request_repaint();
        }
        if response.quiet_toggled {
            self.preferences.quiet_hours.toggle_manual(
                notifications.scheduled_quiet,
                &mut self.surfaces.quiet_bypassed,
            );
            if let Err(error) = self.preferences.save() {
                eprintln!("Unable to save settings: {error}");
            }
        }
        if response.toggle_settings {
            self.surfaces.settings_open = !self.surfaces.settings_open;
            let width = if self.surfaces.settings_open {
                self.surfaces
                    .settings_view
                    .width(context, &self.preferences)
                    .min(width_limit)
            } else {
                widget.width
            };
            self.capsule_state.state.retarget_expanded_width(width);
            self.capsule_state
                .widget_height
                .target(if self.surfaces.settings_open {
                    self.surfaces
                        .settings_view
                        .extra_height(context, &self.preferences)
                        .min(widget.limit[1])
                } else {
                    widget.height
                });
        }
        if response.datasource_requested {
            // Repeated clicks focus the existing window instead of
            // resizing or replacing the expanded capsule.
            self.surfaces.datasource_open = true;
            context.send_viewport_cmd_to(datasource::viewport_id(), egui::ViewportCommand::Focus);
            context.request_repaint();
        }
        if response.settings_changed {
            self.apply_preferences(context);
        }
        if let Some(action) = response.widget_action {
            self.dispatch_widget_action(action, now, context);
        }
    }
}
