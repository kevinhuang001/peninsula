//! Native document reader with a browser fallback.

#[cfg(not(target_os = "macos"))]
mod browser;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(target_os = "macos"))]
pub use browser::Reader;
#[cfg(target_os = "macos")]
pub use macos::Reader;
