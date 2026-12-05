use eframe::egui::Rect;
#[cfg(target_os = "windows")]
use peninsula_platform::window::windows as native;
#[cfg(target_os = "windows")]
use raw_window_handle::HasWindowHandle;

// SetWindowRgn affects both drawing and native hit testing. Transparent canvas
// outside the capsule must not intercept clicks or window drags in other apps.
#[cfg(target_os = "windows")]
pub(crate) fn update_hit_region(
    frame: &eframe::Frame,
    rect: Option<Rect>,
    _dragging: bool,
    pixels_per_point: f32,
) {
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    if let Some(rect) = rect {
        native::set_rounded_region(handle, physical_region(rect, pixels_per_point));
    }
}

fn physical_region(rect: Rect, scale: f32) -> [i32; 5] {
    [
        (rect.left() * scale).floor() as i32,
        (rect.top() * scale).floor() as i32,
        (rect.right() * scale).ceil() as i32 + 1,
        (rect.bottom() * scale).ceil() as i32 + 1,
        (rect.height().min(64.0) * scale).round() as i32,
    ]
}

#[cfg(target_os = "windows")]
pub(crate) fn pointer_inside(
    frame: &eframe::Frame,
    rect: Option<Rect>,
    _pointer: Option<eframe::egui::Pos2>,
    pixels_per_point: f32,
) -> bool {
    let Some([x, y]) = frame.window_handle().ok().and_then(native::local_pointer) else {
        return false;
    };
    rect.is_some_and(|rect| {
        capsule_contains(
            rect,
            eframe::egui::pos2(x as f32 / pixels_per_point, y as f32 / pixels_per_point),
        )
    })
}

fn capsule_contains(rect: Rect, point: eframe::egui::Pos2) -> bool {
    if !rect.contains(point) {
        return false;
    }
    let radius = (rect.height().min(rect.width()) * 0.5).min(32.0);
    let center = eframe::egui::pos2(
        point.x.clamp(rect.left() + radius, rect.right() - radius),
        point.y.clamp(rect.top() + radius, rect.bottom() - radius),
    );
    point.distance_sq(center) <= radius * radius
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
