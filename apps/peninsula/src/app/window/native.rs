#[cfg(target_os = "macos")]
use peninsula_platform::window::macos;
#[cfg(target_os = "macos")]
use raw_window_handle::HasWindowHandle;

#[cfg(target_os = "macos")]
pub(in crate::app) fn configure_floating_window(frame: &eframe::Frame) -> bool {
    frame.window_handle().is_ok_and(macos::configure_floating)
}

#[cfg(target_os = "macos")]
pub(in crate::app) fn update_hit_region(
    frame: &eframe::Frame,
    rect: Option<eframe::egui::Rect>,
    dragging: bool,
    _pixels_per_point: f32,
) {
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    if let Some([x, y]) = macos::local_pointer(handle) {
        let inside =
            rect.is_some_and(|bounds| bounds.expand(2.0).contains(eframe::egui::pos2(x, y)));
        macos::set_mouse_passthrough(handle, !inside && !dragging);
    }
}

#[cfg(target_os = "macos")]
pub(in crate::app) fn pointer_inside(
    frame: &eframe::Frame,
    rect: Option<eframe::egui::Rect>,
    _pointer: Option<eframe::egui::Pos2>,
    _pixels_per_point: f32,
) -> bool {
    frame
        .window_handle()
        .ok()
        .and_then(macos::local_pointer)
        .is_some_and(|[x, y]| rect.is_some_and(|bounds| bounds.contains(eframe::egui::pos2(x, y))))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(in crate::app) fn pointer_inside(
    _frame: &eframe::Frame,
    rect: Option<eframe::egui::Rect>,
    pointer: Option<eframe::egui::Pos2>,
    _pixels_per_point: f32,
) -> bool {
    pointer.is_some_and(|point| rect.is_some_and(|bounds| bounds.contains(point)))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(in crate::app) fn update_hit_region(
    _frame: &eframe::Frame,
    _rect: Option<eframe::egui::Rect>,
    _dragging: bool,
    _pixels_per_point: f32,
) {
}

#[cfg(not(target_os = "macos"))]
pub(in crate::app) fn configure_floating_window(_frame: &eframe::Frame) -> bool {
    true
}
mod drag;
pub use drag::WindowDrag;

#[cfg(target_os = "macos")]
mod scroll;
#[cfg(target_os = "macos")]
pub(in crate::app) use scroll::ScrollMonitor;

#[cfg(any(target_os = "windows", test))]
mod windows;
#[cfg(target_os = "windows")]
pub(in crate::app) use windows::{pointer_inside, update_hit_region};

#[derive(Default)]
pub(in crate::app) struct HoverFocus {
    inside: bool,
}
impl HoverFocus {
    pub fn entered(&mut self, inside: bool) -> bool {
        let entered = inside && !self.inside;
        self.inside = inside;
        entered
    }
}
#[cfg(test)]
mod focus_tests;
