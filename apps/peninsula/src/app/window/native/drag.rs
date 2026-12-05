#[cfg(target_os = "macos")]
use raw_window_handle::HasWindowHandle;

#[derive(Default)]
pub struct WindowDrag {
    #[cfg(target_os = "macos")]
    native: peninsula_platform::window::macos::Drag,
}

impl WindowDrag {
    pub fn begin(&mut self, _frame: &eframe::Frame, _ctx: &eframe::egui::Context) {
        #[cfg(target_os = "macos")]
        if let Ok(handle) = _frame.window_handle() {
            self.native.begin(handle);
        }
        #[cfg(not(target_os = "macos"))]
        _ctx.send_viewport_cmd(eframe::egui::ViewportCommand::StartDrag);
    }

    pub fn update(&mut self, _frame: &eframe::Frame) -> bool {
        #[cfg(target_os = "macos")]
        return self.native.update(_frame.window_handle().ok());
        #[cfg(not(target_os = "macos"))]
        false
    }
}
