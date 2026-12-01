use super::forms;
use eframe::egui;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
use windows as platform;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Enabled,
    Disabled,
    #[cfg(target_os = "macos")]
    RequiresApproval,
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    Unavailable(&'static str),
}

#[derive(Clone, Debug, Default)]
pub(super) struct StartupPreference {
    status: Option<Result<Status, String>>,
    last_checked: Option<Instant>,
    change_error: Option<String>,
}

impl StartupPreference {
    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        const LABEL: &str = "开机自启";
        const REFRESH: Duration = Duration::from_secs(1);

        let now = Instant::now();
        let measure = ui.is_sizing_pass();
        if !measure {
            if self.last_checked.is_none_or(|last| now - last >= REFRESH) {
                self.refresh(now);
            }
            ui.ctx().request_repaint_after(REFRESH);
        }

        let status = self.status.as_ref().and_then(|status| status.as_ref().ok());
        let (mut enabled, editable) = match status {
            Some(Status::Enabled) => (true, true),
            Some(Status::Disabled) => (false, true),
            #[cfg(target_os = "macos")]
            Some(Status::RequiresApproval) => (true, true),
            _ => (false, false),
        };
        let changed = forms::input_row(ui, LABEL, |ui| {
            ui.add_enabled_ui(editable, |ui| forms::toggle(ui, &mut enabled, LABEL))
                .inner
        });
        if changed && editable && !measure {
            self.change_error = platform::set_enabled(enabled).err();
            self.refresh(now);
        }

        if let Some(Err(error)) = &self.status {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("无法读取自启状态：{error}"),
            );
        }
        if let Some(error) = &self.change_error {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("无法修改自启设置：{error}"),
            );
        }
        match self.status {
            #[cfg(target_os = "macos")]
            Some(Ok(Status::RequiresApproval)) => {
                ui.label("需要在系统设置中允许灵动岛在登录时打开。");
                if ui.button("打开登录项设置").clicked() && !measure {
                    platform::open_settings();
                }
            }
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            Some(Ok(Status::Unavailable(reason))) => {
                ui.label(reason);
            }
            _ => {}
        }
    }

    fn refresh(&mut self, now: Instant) {
        self.status = Some(platform::status());
        self.last_checked = Some(now);
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    use super::Status;

    pub(super) fn status() -> Result<Status, String> {
        Ok(Status::Unavailable("当前系统不支持开机自启。"))
    }

    pub(super) fn set_enabled(_: bool) -> Result<(), String> {
        Err("当前系统不支持开机自启。".into())
    }
}
