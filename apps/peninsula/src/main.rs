#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;

fn main() -> eframe::Result<()> {
    let _instance = match peninsula_platform::single_instance::InstanceGuard::acquire()
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?
    {
        Some(instance) => instance,
        None => return Ok(()),
    };
    app::run()
}
