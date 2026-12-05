#![cfg_attr(windows, windows_subsystem = "windows")]

mod capsule;
mod fonts;
mod frame;
mod runtime;
mod surfaces;
mod widgets;
mod window;

use capsule::CapsuleState;
use eframe::egui;
use peninsula_ui::assets::icons::Icons;
use runtime::ApplicationRuntime;
use surfaces::{
    datasource::icons::DataSourceIcons,
    settings::{AppPreferences, SettingsView},
    unlock::UnlockView,
    Surfaces,
};
use window::{widget_limit, WindowState, INITIAL_WINDOW_SIZE};

fn main() -> eframe::Result<()> {
    let _instance = match peninsula_platform::single_instance::InstanceGuard::acquire()
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?
    {
        Some(instance) => instance,
        None => return Ok(()),
    };
    run()
}

struct IslandApp {
    datasource_icons: DataSourceIcons,
    unlock: UnlockView,
    icons: Icons,
    preferences: AppPreferences,
    settings_revision: u64,
    runtime: ApplicationRuntime,
    capsule_state: CapsuleState,
    window_state: WindowState,
    surfaces: Surfaces,
}

impl IslandApp {
    fn new(context: &egui::Context) -> Self {
        let mut preferences = AppPreferences::load();
        surfaces::settings::theme::install(
            context,
            preferences.accent_color,
            preferences.text_scale,
        );
        let runtime = ApplicationRuntime::open(preferences.contribution_preferences());
        let extensions = &runtime.extensions;
        preferences.read_extension_settings(extensions);
        let active_widget = extensions.widget_ids()[0].clone();
        let window_state = WindowState::default();
        let initial_widget_height = extensions.widget_size(
            &active_widget,
            None,
            widget_limit(window_state.window_size),
            [None; 2],
        )[1];
        if preferences.sync_contributions(extensions.registry()) {
            let _ = preferences.save();
        }
        preferences.read_contribution_settings(extensions);
        let secret_index_path = extensions.data_dir().join("secret-keys.json");
        let secret_keys = std::fs::read(&secret_index_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
            .unwrap_or_default();
        let settings_view = SettingsView::default().with_secret_store(
            runtime.secret_store.clone(),
            secret_index_path,
            &secret_keys,
        );
        let settings_revision = extensions.registry_revision();
        Self {
            settings_revision,
            datasource_icons: Default::default(),
            unlock: Default::default(),
            icons: Icons::load(context),
            preferences,
            runtime,
            capsule_state: CapsuleState::new(active_widget, initial_widget_height),
            window_state,
            surfaces: Surfaces::new(settings_view),
        }
    }
}

fn run() -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("灵动岛")
        .with_inner_size(INITIAL_WINDOW_SIZE)
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_position([355.0, 64.0]);
    eframe::run_native(
        "灵动岛",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            fonts::install(&cc.egui_ctx);
            Ok(Box::new(IslandApp::new(&cc.egui_ctx)))
        }),
    )
}
