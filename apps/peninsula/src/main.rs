#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
use peninsula_builtins as builtins;
pub use peninsula_contracts as contracts;
use peninsula_core as core;
use peninsula_extension as extension;
use peninsula_platform as platform;
pub use peninsula_sdk as sdk;
pub use peninsula_ui as ui;

fn main() -> eframe::Result<()> {
    let _instance = match platform::single_instance::InstanceGuard::acquire()
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?
    {
        Some(instance) => instance,
        None => return Ok(()),
    };
    app::run()
}
