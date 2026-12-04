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
pub enum Status {
    Enabled,
    Disabled,
    #[cfg(target_os = "macos")]
    RequiresApproval,
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    Unavailable(&'static str),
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

pub fn status() -> Result<Status, String> {
    platform::status()
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    platform::set_enabled(enabled)
}

#[cfg(target_os = "macos")]
pub fn open_settings() {
    platform::open_settings();
}
