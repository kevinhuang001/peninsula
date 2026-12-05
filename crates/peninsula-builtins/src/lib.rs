pub mod bilibili;
mod calendar;
mod device;
pub mod download;
mod health;
pub mod kuaidi;
pub mod mail;
mod market;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod music;
pub mod performance;
pub mod pomodoro;
mod registry;
mod rss;
mod shared;
mod svg;
pub mod weather;

pub use registry::runtimes;
