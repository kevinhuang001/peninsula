mod native;
mod trackpad;

use self::native as platform;
use super::capsule;
use super::widgets;
use super::IslandApp;
use crate::widgets::layout::WidgetFrame;
use eframe::egui::{self, Vec2};
use peninsula_contracts::{ExtensionId, WidgetView};
use std::time::{Duration, Instant};

const SCREEN_FRACTION: f32 = 0.75;
pub(super) const INITIAL_WINDOW_SIZE: [f32; 2] = [720.0, 372.0];
pub(super) const WINDOW_TOP_PADDING: f32 = 4.0;

pub(super) struct WindowState {
    window_drag: native::WindowDrag,
    hover_focus: native::HoverFocus,
    trackpad_swipe: trackpad::TrackpadSwipe,
    #[cfg(target_os = "macos")]
    scroll_monitor: Option<native::ScrollMonitor>,
    last_platform_check: Option<Instant>,
    pub(super) window_size: Vec2,
    monitor_size: Option<Vec2>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            window_drag: native::WindowDrag::default(),
            hover_focus: native::HoverFocus::default(),
            trackpad_swipe: trackpad::TrackpadSwipe::default(),
            #[cfg(target_os = "macos")]
            scroll_monitor: None,
            last_platform_check: None,
            window_size: Vec2::from(INITIAL_WINDOW_SIZE),
            monitor_size: None,
        }
    }
}

pub(super) struct WindowInput<'a> {
    pub now: Instant,
    pub dt: f32,
    pub pointer: Option<egui::Pos2>,
    pub rect: Option<egui::Rect>,
    pub drag_started: bool,
    pub alert_visible: bool,
    pub handoff_active: bool,
    pub page_before_input: &'a ExtensionId,
    pub widget_ids: &'a [ExtensionId],
    pub widget_view: &'a WidgetView,
}

impl IslandApp {
    pub(super) fn update_viewport_size(&mut self, context: &egui::Context, capsule_width: f32) {
        let (monitor, outer) = context.input(|input| {
            let viewport = input.viewport();
            (viewport.monitor_size, viewport.outer_rect)
        });
        let Some(monitor) = monitor.filter(|size| size.is_finite() && size.x > 0.0 && size.y > 0.0)
        else {
            return;
        };
        self.window_state.monitor_size = Some(monitor);
        let mut size = (monitor * SCREEN_FRACTION).floor().max(Vec2::splat(1.0));
        // A lyric may exceed the normal widget canvas. Keep room for the
        // spring overshoot as well, so the native window cannot crop it.
        // Wide lyrics can overshoot the normal viewport budget, but never
        // create a native window wider than the actual monitor.
        size.x = size
            .x
            .max((capsule_width * 1.08).ceil())
            .min((monitor.x - 8.0).max(1.0));
        if self.window_state.window_size == size {
            return;
        }
        context.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        if let Some(rect) = outer {
            // Preserve the center of the pill and its top edge when changing displays.
            let position = egui::pos2(rect.center().x - size.x * 0.5, rect.top());
            context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
        }
        self.window_state.window_size = size;
    }

    pub(super) fn screen_size(&self) -> Vec2 {
        self.window_state
            .monitor_size
            .unwrap_or(self.window_state.window_size / SCREEN_FRACTION)
    }

    pub(super) fn surface_limit(&self) -> [f32; 2] {
        widget_limit((self.screen_size() * SCREEN_FRACTION).floor())
    }

    pub(super) fn configure_window(&mut self, frame: &eframe::Frame, now: Instant) {
        if self
            .window_state
            .last_platform_check
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1))
        {
            platform::configure_floating_window(frame);
            self.window_state.last_platform_check = Some(now);
        }
    }

    pub(super) fn defer_collapse_after_page_shrink(
        &mut self,
        context: &egui::Context,
        frame: &eframe::Frame,
        pointer: Option<egui::Pos2>,
        widget: &WidgetFrame,
        alert_visible: bool,
        now: Instant,
    ) {
        if let Some(previous) = self.capsule_state.page_switch_from.take() {
            let next = capsule::resized_bounds(previous, widget.width, widget.height);
            if self.capsule_state.state.expanded
                && !self.surfaces.settings_open
                && !alert_visible
                && (next.height() + 1.0 < previous.height()
                    || next.width() + 1.0 < previous.width())
                && platform::pointer_inside(
                    frame,
                    Some(previous),
                    pointer,
                    context.pixels_per_point(),
                )
                && !platform::pointer_inside(frame, Some(next), pointer, context.pixels_per_point())
            {
                self.capsule_state.state.defer_collapse_after_shrink();
                self.capsule_state.page_edge_grace =
                    Some((previous, now + Duration::from_millis(1000)));
            }
        }
    }

    pub(super) fn finish_window_input(
        &mut self,
        context: &egui::Context,
        frame: &mut eframe::Frame,
        input: WindowInput<'_>,
    ) -> bool {
        let WindowInput {
            now,
            dt,
            pointer,
            rect: interactive_rect,
            drag_started,
            alert_visible,
            handoff_active,
            page_before_input,
            widget_ids,
            widget_view,
        } = input;
        let dragging = self.window_state.window_drag.update(frame);
        let can_turn_page =
            self.capsule_state.state.expanded && !alert_visible && !self.surfaces.settings_open;
        let grace_rect = self
            .capsule_state
            .page_edge_grace
            .take()
            .filter(|(rect, deadline)| {
                can_turn_page
                    && now < *deadline
                    && platform::pointer_inside(
                        frame,
                        Some(*rect),
                        pointer,
                        context.pixels_per_point(),
                    )
            });
        self.capsule_state.page_edge_grace = grace_rect;
        let swipe_region = match grace_rect {
            Some((previous, _)) => {
                Some(interactive_rect.map_or(previous, |rect| rect.union(previous)))
            }
            None => interactive_rect,
        };
        let menu_rect = peninsula_ui::renderer::context_menu_rect(context);
        let hit_region = match (swipe_region, menu_rect) {
            (Some(rect), Some(menu)) => Some(rect.union(menu)),
            (rect, menu) => rect.or(menu),
        };
        platform::update_hit_region(frame, hit_region, dragging, context.pixels_per_point());

        let hovering =
            platform::pointer_inside(frame, interactive_rect, pointer, context.pixels_per_point());
        if self.window_state.hover_focus.entered(hovering) {
            context.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if hovering && alert_visible {
            self.runtime.keep_alert_visible(now);
        }
        let (scroll, time, modifiers) =
            context.input(|input| (input.raw_scroll_delta, input.time, input.modifiers));
        let swipe_hovering =
            platform::pointer_inside(frame, swipe_region, pointer, context.pixels_per_point());
        let eligible = swipe_hovering
            && !interactive_rect
                .zip(pointer)
                .is_some_and(|(rect, point)| capsule::navigation_rect(rect).contains(point))
            && can_turn_page
            && !peninsula_ui::renderer::scrolls_horizontally(widget_view)
            && modifiers == egui::Modifiers::NONE;
        #[cfg(target_os = "macos")]
        let native_samples = {
            if self.window_state.scroll_monitor.is_none() {
                self.window_state.scroll_monitor = platform::ScrollMonitor::new(frame);
            }
            self.window_state
                .scroll_monitor
                .as_ref()
                .map_or_else(Vec::new, platform::ScrollMonitor::drain)
        };
        let mut directions = Vec::new();
        #[cfg(target_os = "macos")]
        for &(phase, delta) in &native_samples {
            directions.extend(
                self.window_state
                    .trackpad_swipe
                    .phased(phase, delta, eligible),
            );
        }
        #[cfg(target_os = "macos")]
        let use_raw_scroll = native_samples.is_empty();
        #[cfg(not(target_os = "macos"))]
        let use_raw_scroll = true;
        if use_raw_scroll {
            directions.extend(
                self.window_state
                    .trackpad_swipe
                    .update(scroll, time, eligible),
            );
        }
        if can_turn_page && &self.capsule_state.active_widget == page_before_input {
            if let Some(direction) = context
                .input(widgets::key_direction)
                .filter(|_| !context.wants_keyboard_input())
            {
                directions.clear();
                directions.push(direction);
            }
            for direction in directions {
                self.capsule_state.active_widget =
                    widgets::next_widget(&self.capsule_state.active_widget, widget_ids, direction);
                context.request_repaint();
            }
        }
        if &self.capsule_state.active_widget != page_before_input && swipe_hovering {
            self.capsule_state.page_switch_from = swipe_region;
        }
        if drag_started {
            self.window_state.window_drag.begin(frame, context);
        }
        if !handoff_active
            && self.capsule_state.state.observe_interaction(
                hovering || dragging || alert_visible || menu_rect.is_some(),
                self.surfaces.settings_open,
                dt,
            )
        {
            context.request_repaint();
        }
        dragging
    }
}

pub(super) fn widget_limit(window_size: Vec2) -> [f32; 2] {
    [
        window_size.x,
        (window_size.y
            - WINDOW_TOP_PADDING
            - capsule::EXPANDED_BASE_HEIGHT
            - capsule::NAVIGATION_HEIGHT)
            .max(0.0),
    ]
}
