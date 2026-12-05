//! Native window operations on handles supplied by the application.

#[cfg(any(target_os = "macos", test))]
mod drag;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;
