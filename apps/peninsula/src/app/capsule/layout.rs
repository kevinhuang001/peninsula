use crate::app::icons::Icons;
use crate::app::surfaces::settings::AppPreferences;
use eframe::egui;
use peninsula_contracts::view::MAX_CONTENT_WIDTH;
use peninsula_contracts::{CapsuleView, Prompt};
use peninsula_ui::renderer;

pub(in crate::app) const CAPSULE_HEIGHT: f32 = 44.0;
pub(in crate::app) const CHIP_HEIGHT: f32 = 28.0;
pub(in crate::app) const ITEM_GAP: f32 = 6.0;
pub(in crate::app) const HORIZONTAL_PADDING: f32 = 16.0;

const MIN_WIDTH: f32 = 64.0;
const MAX_WIDTH: f32 = 600.0;

pub(in crate::app) struct CapsuleItem<'a> {
    pub view: &'a CapsuleView,
    preferred_width: f32,
    min_width: f32,
    pub exclusive: bool,
    pub prompt: Option<Prompt>,
}

impl<'a> From<&'a CapsuleView> for CapsuleItem<'a> {
    fn from(view: &'a CapsuleView) -> Self {
        Self {
            view,
            preferred_width: view.preferred_width,
            min_width: view.min_width,
            exclusive: false,
            prompt: None,
        }
    }
}

/// Resolve font-dependent widths using the same renderer as paint.
pub(in crate::app) fn measure_views<'a>(
    context: &egui::Context,
    available: impl IntoIterator<Item = &'a CapsuleView>,
    icons: &Icons,
    text_size: f32,
) -> Vec<CapsuleItem<'a>> {
    available
        .into_iter()
        .map(|view| {
            let mut item = CapsuleItem::from(view);
            if view.fit_width || renderer::is_multiline_capsule(&view.content) {
                // Include the chip insets and round up so fractional metrics
                // cannot introduce an ellipsis on the last glyph.
                let width = (renderer::capsule_content_width(
                    context,
                    &view.content,
                    MAX_CONTENT_WIDTH - 6.0,
                    icons,
                    text_size,
                ) + 6.0)
                    .ceil();
                item.preferred_width = width.max(item.min_width);
                item.min_width = item.preferred_width;
            }
            item
        })
        .collect()
}

pub(in crate::app) fn item_widths(
    preferences: &AppPreferences,
    available: &[CapsuleItem<'_>],
) -> Vec<f32> {
    if available.iter().any(|item| item.exclusive) {
        return available
            .iter()
            .filter(|item| item.exclusive)
            .map(|item| item.preferred_width)
            .collect();
    }
    let mut widths = available
        .iter()
        .filter(|v| {
            preferences.mascot_enabled
                && v.view.id.as_str() == peninsula_core::mascot::MASCOT_SLOT_ID
        })
        .map(|v| v.preferred_width)
        .collect::<Vec<_>>();
    for item in preferences.ordered_capsule_items() {
        if preferences.is_enabled(&item.id) {
            if let Some(view) = available.iter().find(|view| view.view.id == item.id) {
                widths.push(view.preferred_width);
            }
        }
    }
    widths
}

pub(in crate::app) fn width(preferences: &AppPreferences, available: &[CapsuleItem<'_>]) -> f32 {
    if let Some(prompt) = available.iter().find_map(|item| item.prompt.as_ref()) {
        return prompt.preferred_width.clamp(MIN_WIDTH, MAX_WIDTH);
    }
    let widths = item_widths(preferences, available);
    if widths.is_empty() {
        return MIN_WIDTH;
    }
    let required = widths.iter().sum::<f32>()
        + ITEM_GAP * widths.len().saturating_sub(1) as f32
        + HORIZONTAL_PADDING;
    let fits_content = available.iter().any(|view| {
        (view.view.fit_width || renderer::is_multiline_capsule(&view.view.content))
            && preferences.is_enabled(&view.view.id)
    });
    if fits_content {
        required.clamp(MIN_WIDTH, MAX_CONTENT_WIDTH)
    } else {
        required.clamp(MIN_WIDTH, MAX_WIDTH)
    }
}

pub(in crate::app) fn fitted_widths(views: &[&CapsuleItem<'_>], capsule_width: f32) -> Vec<f32> {
    let available =
        (capsule_width - HORIZONTAL_PADDING - ITEM_GAP * views.len().saturating_sub(1) as f32)
            .max(0.0);
    let preferred: f32 = views.iter().map(|view| view.preferred_width).sum();
    let minimum: f32 = views
        .iter()
        .map(|view| view.min_width.min(view.preferred_width))
        .sum();
    views
        .iter()
        .map(|view| {
            let floor = view.min_width.min(view.preferred_width);
            if available >= preferred {
                view.preferred_width
            } else if available >= minimum {
                floor
                    + (view.preferred_width - floor)
                        * ((available - minimum) / (preferred - minimum))
            } else {
                floor * (available / minimum)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lyric_tests;
