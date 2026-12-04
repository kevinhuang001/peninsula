use eframe::egui::{self, Vec2};
use peninsula_contracts::{ExtensionId, NotificationKey, WidgetView};
use std::{sync::Arc, time::Instant};

mod capsule;
mod fonts;
mod frame;
use peninsula_ui::assets::icons;
#[cfg(test)]
mod mascot_rendering_tests;
#[cfg(test)]
mod reader_rendering_tests;
mod runtime;
mod surfaces;
use runtime::ApplicationRuntime;
mod widgets;
mod window;

use capsule::state::IslandState;
use icons::Icons;
use surfaces::settings::{AppPreferences, SettingsView};
use widgets::layout::FittedMeasure;
use window::widget_limit;

const INITIAL_WINDOW_SIZE: [f32; 2] = [720.0, 372.0];
const WINDOW_TOP_PADDING: f32 = 4.0;
struct CapsuleState {
    state: IslandState,
    fitted_measure: Option<FittedMeasure>,
    last_expanded_width: Option<f32>,
    page_switch_from: Option<egui::Rect>,
    active_widget: ExtensionId,
    widget_height: capsule::animation::Spring,
    page_edge_grace: Option<(egui::Rect, Instant)>,
}

struct WindowState {
    window_drag: window::native::WindowDrag,
    hover_focus: window::native::HoverFocus,
    trackpad_swipe: window::trackpad::TrackpadSwipe,
    #[cfg(target_os = "macos")]
    scroll_monitor: Option<window::native::ScrollMonitor>,
    last_platform_check: Option<Instant>,
    window_size: Vec2,
    monitor_size: Option<Vec2>,
}

struct Surfaces {
    datasource_view: surfaces::datasource::DataSourceView,
    datasource_open: bool,
    settings_view: SettingsView,
    settings_open: bool,
    dashboard_open: bool,
    notification_center_page: usize,
    center_view: Option<((u64, usize), Arc<WidgetView>)>,
    alert_surface: Option<(NotificationKey, surfaces::notifications::AlertSurface)>,
    quiet_bypassed: bool,
}

struct IslandApp {
    datasource_icons: surfaces::datasource::icons::DataSourceIcons,
    unlock: surfaces::unlock::UnlockView,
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
        let runtime = ApplicationRuntime::open(&preferences);
        let extensions = &runtime.extensions;
        preferences.read_extension_settings(extensions);
        let active_widget = extensions.widget_ids()[0].clone();
        let window_size = Vec2::from(INITIAL_WINDOW_SIZE);
        let initial_widget_height =
            extensions.widget_size(&active_widget, None, widget_limit(window_size), [None; 2])[1];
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
            capsule_state: CapsuleState {
                state: IslandState::default(),
                fitted_measure: None,
                last_expanded_width: None,
                page_switch_from: None,
                active_widget: active_widget.clone(),
                widget_height: capsule::animation::Spring::new(initial_widget_height),
                page_edge_grace: None,
            },
            window_state: WindowState {
                window_drag: window::native::WindowDrag::default(),
                hover_focus: window::native::HoverFocus::default(),
                trackpad_swipe: window::trackpad::TrackpadSwipe::default(),
                #[cfg(target_os = "macos")]
                scroll_monitor: None,
                last_platform_check: None,
                window_size,
                monitor_size: None,
            },
            surfaces: Surfaces {
                datasource_view: surfaces::datasource::DataSourceView::default(),
                datasource_open: false,
                settings_view,
                settings_open: false,
                dashboard_open: false,
                notification_center_page: 0,
                center_view: None,
                alert_surface: None,
                quiet_bypassed: false,
            },
        }
    }
}

pub fn run() -> eframe::Result<()> {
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
