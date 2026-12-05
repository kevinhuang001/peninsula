mod geometry;

mod extensions;
mod options;
mod search;
mod secrets;
use options::capsule_options;
use options::component_options;

mod general;

use super::{
    forms,
    model::Section,
    notifications,
    quiet_view::{self, QuietDialog},
    startup::StartupPreference,
    theme::{accent_color, accent_selected, BORDER, PANEL, ROW, SECONDARY_TEXT, TEXT},
    AppPreferences,
};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke};
use peninsula_contracts::{ContributionDescriptor, ContributionKind, ExtensionId};
use peninsula_sdk::security::secrets::SecretStore;
use peninsula_ui::theme::typography::Typography;
use std::{collections::HashMap, sync::mpsc::Receiver, time::Instant};

const NAV_BACKGROUND: Color32 = Color32::from_rgb(23, 25, 30);
const SIDEBAR_WIDTH: f32 = 104.0;
const PLUGIN_WIDTH: f32 = 134.0;
const EXTENSION_FORM_WIDTH: f32 = 360.0;
const NOTIFICATION_FORM_WIDTH: f32 = 330.0;
const EXTENSION_FORM_HEIGHT: f32 = 380.0;
const CAPSULE_FONT_PRESETS: [(&str, f32); 4] = [
    ("较小", 9.0),
    ("标准", 11.0),
    ("较大", 13.0),
    ("特大", 15.0),
];
const COLUMN_GAP: f32 = 9.0;
const PANEL_INSET: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
enum CapsuleSection {
    #[default]
    Mascot,
    CapsuleStyle,
    CapsuleSwitch,
    CapsuleOrder,
}

impl CapsuleSection {
    const ALL: [Self; 4] = [
        Self::Mascot,
        Self::CapsuleStyle,
        Self::CapsuleSwitch,
        Self::CapsuleOrder,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Mascot => "Mascot",
            Self::CapsuleStyle => "胶囊样式",
            Self::CapsuleSwitch => "胶囊开关",
            Self::CapsuleOrder => "胶囊顺序",
        }
    }
}

/// Widget switches and ordering remain under the first-level 组件 menu.
/// Capsule controls and typography belong in 胶囊.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
enum ComponentSection {
    #[default]
    WidgetSwitch,
    WidgetOrder,
}

impl ComponentSection {
    const ALL: [Self; 2] = [Self::WidgetSwitch, Self::WidgetOrder];

    fn label(self) -> &'static str {
        match self {
            Self::WidgetSwitch => "组件开关",
            Self::WidgetOrder => "组件顺序",
        }
    }
}

#[derive(Debug, Default)]
pub struct SettingsView {
    section: Section,
    startup: StartupPreference,
    selected: Option<ExtensionId>,
    notification_selected: Option<ExtensionId>,
    capsule_section: CapsuleSection,
    component_section: ComponentSection,
    quiet_dialog: Option<QuietDialog>,
    searches: HashMap<(ExtensionId, String), search::SearchFieldState>,
    /// Incomplete typed edits belong to UI drafts, not persisted extension settings.
    number_drafts: HashMap<(ExtensionId, String), String>,
    /// Persistence failures must remain visible: editing text alone does not
    /// mean the on-disk contribution-settings record was written.
    save_error: Option<String>,
    apply_notice: Option<String>,
    secret_store: Option<SecretStore>,
    secret_keys: Vec<String>,
    secret_key: String,
    secret_value: String,
    secret_status: String,
    secret_index_path: Option<std::path::PathBuf>,
    secret_revealed: bool,
    secret_dialog_open: bool,
    encryption_dialog: Option<bool>,
    encryption_password: String,
    encryption_confirmation: String,
    encryption_task: Option<Receiver<Result<(), String>>>,
    encryption_in_progress: bool,
    encryption_error_at: Option<Instant>,
    encryption_failed: bool,
}

#[derive(Clone, Copy)]
struct Panels {
    navigation: Rect,
    plugins: Option<Rect>,
    form: Rect,
}
impl Panels {
    fn new(capsule: Rect, extensions: bool) -> Self {
        let body = Rect::from_min_max(
            capsule.min + egui::vec2(12.0, 41.0),
            capsule.max - egui::vec2(12.0, 8.0),
        );
        // Keep three columns side by side while the capsule animates; clip the
        // reveal at the shell instead of reflowing the form under its navigation.
        // When the monitor is narrow, give the form most of the available
        // width instead of shrinking every column by the same percentage.
        // Sizes are egui logical points: HiDPI physical scaling is automatic.
        let compact = capsule.width() < 620.0;
        let sidebar_width = if compact {
            SIDEBAR_WIDTH.min((body.width() * 0.20).max(64.0))
        } else {
            SIDEBAR_WIDTH.min(body.width() * 0.24)
        };
        let navigation = Rect::from_min_size(body.min, egui::vec2(sidebar_width, body.height()));
        let remaining = Rect::from_min_max(
            egui::pos2(navigation.right() + COLUMN_GAP, body.top()),
            body.max,
        );
        let plugins = extensions.then(|| {
            Rect::from_min_size(
                remaining.min,
                egui::vec2(
                    if compact {
                        108.0_f32.min(remaining.width() * 0.30)
                    } else {
                        PLUGIN_WIDTH.min(remaining.width() * 0.31)
                    },
                    body.height(),
                ),
            )
        });
        let form = Rect::from_min_max(
            egui::pos2(
                plugins.map_or(remaining.left(), |p| p.right() + COLUMN_GAP),
                body.top(),
            ),
            body.max,
        );
        Self {
            navigation,
            plugins,
            form,
        }
    }
}

impl SettingsView {
    pub fn with_secret_store(
        mut self,
        store: SecretStore,
        index_path: std::path::PathBuf,
        index: &[String],
    ) -> Self {
        self.secret_store = Some(store);
        self.secret_index_path = Some(index_path);
        self.secret_keys = index.to_vec();
        self
    }
    // A fixed canvas is used only by existing interaction fixtures.
    #[cfg(test)]
    pub const WIDTH: f32 = 680.0;

    fn content(&mut self, ui: &mut egui::Ui, prefs: &mut AppPreferences) -> bool {
        match self.section {
            Section::General => self.general(ui, prefs),
            Section::Capsule => capsule_options(ui, prefs, self.capsule_section),
            Section::Components => component_options(ui, prefs, self.component_section),
            Section::Extensions => self.extension_form(ui, prefs),
            Section::Notifications => notifications::options(
                ui,
                prefs,
                self.notification_selected.as_ref(),
                &mut self.number_drafts,
            ),
            Section::Secrets => self.secrets(ui),
            Section::About => {
                about(ui);
                false
            }
            Section::QuietHours => false,
        }
    }

    pub(in crate::app) fn selected_extension(&self) -> Option<&ExtensionId> {
        (self.section == Section::Extensions)
            .then_some(self.selected.as_ref())
            .flatten()
    }

    pub(in crate::app) fn set_save_error(&mut self, error: Option<String>) {
        self.save_error = error;
    }

    pub(in crate::app) fn set_apply_notice(&mut self, message: Option<String>) {
        self.apply_notice = message;
    }

    pub(in crate::app) fn show(
        &mut self,
        ui: &mut egui::Ui,
        capsule: Rect,
        prefs: &mut AppPreferences,
    ) -> bool {
        self.poll_encryption();
        if capsule.width() < 180.0 || capsule.height() < 60.0 {
            return false;
        }
        let mut surface = child(ui, capsule, "settings-surface");
        configure(&mut surface);
        // Pick a menu before computing columns, so navigation and content update
        // in the same pass and cannot show the previous menu's selection.
        let nav_rect = Panels::new(capsule, false).navigation;
        panel(&surface, nav_rect, NAV_BACKGROUND);
        self.navigation(&mut surface, nav_rect);
        let panels = Panels::new(
            capsule,
            matches!(
                self.section,
                Section::Extensions
                    | Section::Capsule
                    | Section::Components
                    | Section::Notifications
            ),
        );
        if let Some(plugins) = panels.plugins {
            panel(&surface, plugins, NAV_BACKGROUND);
            match self.section {
                Section::Capsule => self.capsule_navigation(&mut surface, plugins),
                Section::Components => self.component_navigation(&mut surface, plugins),
                Section::Notifications => {
                    self.notification_navigation(&mut surface, plugins, prefs)
                }
                _ => self.plugins(&mut surface, plugins, prefs),
            }
        }
        panel(&surface, panels.form, PANEL);
        let mut content = child(
            &mut surface,
            panels.form.shrink(PANEL_INSET),
            "settings-form",
        );
        if self.section == Section::QuietHours {
            return self.quiet(&mut content, panels.form.shrink(PANEL_INSET), prefs);
        }
        if let Some(error) = &self.save_error {
            content.colored_label(
                content.visuals().error_fg_color,
                format!("设置未保存：{error}"),
            );
            content.add_space(6.0);
        }
        if let Some(message) = &self.apply_notice {
            content.colored_label(content.visuals().warn_fg_color, message);
            content.add_space(6.0);
        }
        let mut changed = false;
        egui::ScrollArea::vertical()
            .id_salt((
                "settings-form-scroll",
                self.section,
                self.selected.clone(),
                self.notification_selected.clone(),
                self.capsule_section,
                self.component_section,
            ))
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut content, |ui| {
                ui.set_width(ui.available_width());
                changed |= self.content(ui, prefs);
            });
        if self.section == Section::Secrets && self.secret_dialog_open {
            changed |= self.secret_editor(&mut surface, panels.form.shrink(PANEL_INSET));
        }
        if self.section == Section::General && self.encryption_dialog.is_some() {
            self.encryption_editor(&mut surface, panels.form.shrink(PANEL_INSET));
        }
        changed
    }

    fn navigation(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut navigation = child(ui, rect.shrink(5.0), "settings-navigation");
        egui::ScrollArea::vertical()
            .id_salt("settings-main-navigation")
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut navigation, |ui| {
                for section in Section::ALL {
                    if menu_row(
                        ui,
                        ("section", section),
                        section.label(),
                        self.section == section,
                        None,
                    ) {
                        self.section = section;
                    }
                }
            });
    }

    fn quiet(&mut self, ui: &mut egui::Ui, rect: Rect, prefs: &mut AppPreferences) -> bool {
        let mut changed = forms::boolean(ui, "开启免打扰", &mut prefs.quiet_hours.manual_enabled);
        forms::section(ui, "定时免打扰");
        let quiet = Rect::from_min_max(egui::pos2(rect.left(), ui.cursor().top() + 5.0), rect.max);
        let mut list = child(ui, quiet, "quiet-schedule-list");
        egui::ScrollArea::vertical()
            .id_salt("quiet-schedules")
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut list, |ui| {
                let height = 28.0 * prefs.quiet_hours.periods().len().max(1) as f32 + 32.0;
                let (body, _) = ui
                    .allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::hover());
                changed |=
                    quiet_view::show(ui, body, &mut prefs.quiet_hours, &mut self.quiet_dialog);
            });
        if rect.height() >= quiet_view::DIALOG_MIN_HEIGHT {
            changed |=
                quiet_view::show_editor(ui, rect, &mut prefs.quiet_hours, &mut self.quiet_dialog);
        }
        changed
    }
}

fn about(ui: &mut egui::Ui) {
    forms::value(ui, "版本", env!("CARGO_PKG_VERSION"));
    forms::row(ui, "项目地址", |ui| {
        ui.hyperlink_to("GitHub ↗", "https://github.com/kevinhuang001/peninsula");
        false
    });
    forms::value(ui, "许可证和更新", "查看项目仓库");
}

fn menu_row(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    name: &str,
    selected: bool,
    enabled: Option<bool>,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), navigation_row_height(ui.ctx())),
        Sense::hover(),
    );
    let response = ui.interact(rect, ui.id().with(id), Sense::click());
    ui.painter().rect_filled(
        rect,
        8.0,
        if selected {
            Color32::from_rgb(42, 46, 54)
        } else {
            NAV_BACKGROUND
        },
    );
    ui.painter().rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        Typography::font_id(ui.ctx(), Typography::BODY),
        if selected { TEXT } else { SECONDARY_TEXT },
    );
    if let Some(enabled) = enabled {
        ui.painter().circle_filled(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            2.5,
            if enabled {
                Color32::from_rgb(97, 222, 174)
            } else {
                Color32::from_rgb(118, 126, 138)
            },
        );
    }
    ui.add_space(4.0);
    response.clicked()
}
fn panel(ui: &egui::Ui, rect: Rect, fill: Color32) {
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
}
fn child(ui: &mut egui::Ui, rect: Rect, id: &str) -> egui::Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // TextEdit draws a focus ring centered on its bounds. Without a small
    // paint allowance, a full-width field loses its left/right focus edges.
    child.set_clip_rect(ui.clip_rect().intersect(rect.expand(2.0)));
    child
}
fn navigation_row_height(context: &egui::Context) -> f32 {
    (32.0 * peninsula_ui::theme::typography::Typography::factor(context))
        .ceil()
        .max(32.0)
}

fn configure(ui: &mut egui::Ui) {
    // Visuals are installed once on Context, including popups and password fields.
    // Space and minimum control height scale with text in logical points.
    let factor = peninsula_ui::theme::typography::Typography::factor(ui.ctx()).max(1.0);
    let style = ui.style_mut();
    style.spacing.item_spacing = egui::vec2(6.0, 4.0 * factor);
    style.spacing.interact_size.y = 24.0 * factor;
}

#[cfg(test)]
mod tests;
