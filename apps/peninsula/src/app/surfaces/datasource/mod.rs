//! Data source manager displayed in its own native viewport.
use crate::app::runtime::{datasource::SourceCommand, ApplicationRuntime};
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Vec2};
use peninsula_core::datasource::{self, Definition, InputType, SourceSnapshot};
use peninsula_ui::theme::typography::Typography;
use std::{collections::HashMap, fs, sync::mpsc};

mod components;
mod diagnostics;
mod dialogs;
mod forms;
pub(in crate::app) mod icons;
mod presentation;
mod support;
mod view;
use components::*;
use support::*;

const LEFT_WIDTH: f32 = 212.0;
const COLUMN_GAP: f32 = 12.0;
const VIEW_WIDTH: f32 = 740.0;
const VIEW_HEIGHT: f32 = 680.0;
const COMPACT_WIDTH: f32 = 620.0;
const DETAIL_WIDTH: f32 = 510.0;

/// Resolution-based layout, never based on physical pixels or OS DPI directly.
fn compact_layout(width: f32) -> bool {
    width < COMPACT_WIDTH
}

fn sidebar_width(width: f32) -> f32 {
    LEFT_WIDTH.min((width * 0.32).max(164.0))
}

pub(in crate::app) fn preferred_size(limit: [f32; 2]) -> Vec2 {
    // The available native viewport is already in logical points after OS
    // DPI scaling. Never request a surface bigger than its actual bounds.
    Vec2::new(
        VIEW_WIDTH.min(limit[0].max(1.0)),
        VIEW_HEIGHT.min(limit[1].max(1.0)),
    )
}

pub(in crate::app) fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("peninsula-data-sources")
}

/// Data sources live in a resizable OS window, not in the dynamic capsule.
/// The embedded fallback is used only when the eframe integration does not
/// support additional native viewports.
pub(in crate::app) fn show_window(
    context: &egui::Context,
    view: &mut DataSourceView,
    runtime: &mut ApplicationRuntime,
    preferences: &mut super::settings::AppPreferences,
    monitor: Vec2,
) -> (bool, bool) {
    let size = preferred_size([monitor.x * 0.90, monitor.y * 0.90]);
    let builder = egui::ViewportBuilder::default()
        .with_title("Peninsula 数据源")
        .with_inner_size(size)
        .with_min_inner_size([360.0, 320.0]);
    let sources = runtime.source_snapshots();
    let storage_error = runtime.source_storage_error().map(str::to_owned);
    let mut edit = |command: SourceCommand<'_>| runtime.edit_source(command);
    let mut panel = SourcePanel {
        sources: &sources,
        storage_error: storage_error.as_deref(),
        edit: &mut edit,
    };
    let mut close = false;
    let mut changed = false;
    context.show_viewport_immediate(viewport_id(), builder, |context, class| {
        if context.input(|input| {
            (class != egui::ViewportClass::Embedded && input.viewport().close_requested())
                || input.key_pressed(egui::Key::Escape)
        }) {
            close = true;
            return;
        }
        if class == egui::ViewportClass::Embedded {
            let mut open = true;
            egui::Window::new("Peninsula 数据源")
                .open(&mut open)
                .default_size(size)
                .resizable(true)
                .show(context, |ui| {
                    changed |= view.show(ui, &mut panel, preferences);
                });
            close = !open;
        } else {
            egui::CentralPanel::default().show(context, |ui| {
                ui.add_space(8.0);
                changed |= view.show(ui, &mut panel, preferences);
            });
        }
    });
    (close, changed)
}

#[cfg(test)]
mod responsive_tests;

#[derive(Default)]
pub(in crate::app) struct DataSourceView {
    selected: Option<String>,
    candidate: Option<Definition>,
    candidate_icon: Option<egui::TextureHandle>,
    allow_private_network: bool,
    status: String,
    status_source: Option<String>,
    preferences_dirty: bool,
    delete_candidate: Option<String>,
    text_drafts: HashMap<String, String>,
    runtime_drafts: HashMap<String, String>,
    picker: Option<mpsc::Receiver<Result<Option<Definition>, String>>>,
}

type SourceEdit<'a> = dyn FnMut(SourceCommand<'_>) -> Result<(), String> + 'a;

struct SourcePanel<'a> {
    sources: &'a [SourceSnapshot],
    storage_error: Option<&'a str>,
    edit: &'a mut SourceEdit<'a>,
}
