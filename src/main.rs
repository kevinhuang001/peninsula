#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod builtins;
pub use peninsula_contracts as contracts;
mod core;
pub mod extension;
pub mod sdk;
mod single_instance;
pub mod ui;

fn main() -> eframe::Result<()> {
    let _instance = match single_instance::InstanceGuard::acquire()
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?
    {
        Some(instance) => instance,
        None => return Ok(()),
    };
    app::run()
}
