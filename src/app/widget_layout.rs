use super::{capsule, IslandApp};
use crate::extension::{ExtensionId, WidgetView, NOTIFICATION_CENTER_ID};
use eframe::egui::{self, Vec2};
use std::{sync::Arc, time::Instant};

/// Widths are based on logical monitor points, so HiDPI scaling is already
/// accounted for. Square-root growth keeps large desktops from producing
/// disproportionately wide minimums; upper and lower scale caps bound it.
pub(super) fn width_range(screen_width: f32) -> [f32; 2] {
    let screen = if screen_width.is_finite() {
        screen_width.max(1.0)
    } else {
        1440.0
    };
    let scale = (screen / 1440.0).sqrt().clamp(0.85, 1.25);
    let available = (screen - 32.0).max(1.0);
    let maximum = (560.0 * scale).round().min(available);
    let minimum = (280.0 * scale).round().min(maximum);
    [minimum, maximum]
}

pub(super) fn minimum_widget_size(screen: Vec2) -> Vec2 {
    // Width grows gently with logical screen resolution; height retains its reference ratio.
    egui::vec2(
        width_range(screen.x)[0],
        (screen.y * (160.0 / 900.0)).round(),
    )
}

pub(super) struct FittedMeasure {
    view: Arc<WidgetView>,
    key: [f32; 2],
    width: Option<f32>,
    height: Option<(f32, f32)>,
}

pub(super) struct WidgetFrame {
    pub ids: Vec<ExtensionId>,
    pub titles: Vec<String>,
    pub title: String,
    pub view: Option<Arc<WidgetView>>,
    pub width: f32,
    pub height: f32,
    pub content_height: f32,
    pub limit: [f32; 2],
}

impl IslandApp {
    pub(super) fn prepare_widget(
        &mut self,
        context: &egui::Context,
        now: Instant,
        mut widget_limit: [f32; 2],
    ) -> WidgetFrame {
        let mut widget_ids = self.extensions.widget_ids();
        widget_ids[1..].sort_by_key(|id| {
            self.preferences
                .widget_order
                .iter()
                .position(|saved| saved == id)
                .unwrap_or(usize::MAX)
        });
        let widget_titles: Vec<_> = widget_ids
            .iter()
            .map(|id| self.extensions.widget_title(id))
            .collect();
        if !widget_ids.contains(&self.active_widget) {
            self.active_widget = widget_ids[0].clone();
        }
        self.clamp_notification_center_page();
        for id in self.scheduler.take_invalidated() {
            self.extensions.invalidate_views(&id);
        }
        let widget_view = if self.active_widget.as_str() == NOTIFICATION_CENTER_ID {
            Some(self.notification_center_view())
        } else {
            self.extensions.widget_view(&self.active_widget, now)
        };
        let widths = width_range(self.screen_size().x);
        // Month calendars have seven independently sized weekday columns.
        // Honor their sum as the content-derived preferred width rather than
        // forcing every column to the width of the longest holiday word.
        let width_cap = if self.active_widget.as_str() == "builtin.calendar/month" {
            widget_view
                .as_ref()
                .map(|view| view.preferred_size[0].max(widths[1]))
                .unwrap_or(widths[1])
                .min(1050.0)
        } else {
            widths[1]
        };
        widget_limit[0] = widget_limit[0].min(width_cap);
        let minimum = minimum_widget_size(self.screen_size());
        // Retain the source Arc so pointer identity cannot be recycled. Measure
        // only on data/layout changes, never on every frame of the capsule spring.
        if let Some(view) = widget_view.as_ref() {
            let key = [widget_limit[0], context.pixels_per_point()];
            if self
                .fitted_measure
                .as_ref()
                .is_none_or(|cached| !Arc::ptr_eq(&cached.view, view) || cached.key != key)
            {
                self.fitted_measure = Some(FittedMeasure {
                    view: view.clone(),
                    key,
                    width: view.bounds.fit_width.then(|| {
                        let limit = capsule::body_size(widget_limit[0], 0.0).x;
                        (crate::ui::renderer::natural_content_width(
                            context,
                            &view.root,
                            limit,
                            &self.icons,
                        ) + 2.0 * capsule::BODY_SIDE
                            + 1.0)
                            .ceil()
                    }),
                    height: None,
                });
            }
        } else {
            self.fitted_measure = None;
        }
        let fitted_width = self.fitted_measure.as_ref().and_then(|cached| cached.width);
        let [widget_width, preferred_height] = self.extensions.widget_size(
            &self.active_widget,
            widget_view.as_deref(),
            widget_limit,
            [fitted_width, None],
        );
        let widget_width = widget_width
            .max(
                capsule::navigation_width(context, &widget_ids, &widget_titles)
                    .min(widget_limit[0]),
            )
            .max(minimum.x.min(widget_limit[0]))
            .min(widget_limit[0]);
        let content_height =
            if let Some(view) = widget_view.as_deref().filter(|view| view.bounds.fit_height) {
                let body_width = capsule::body_size(widget_width, 0.0).x;
                let cache = self.fitted_measure.as_mut().unwrap();
                let measured = match cache.height {
                    Some((width, height)) if width == body_width => height,
                    _ => {
                        let height = crate::ui::renderer::content_height(
                            context,
                            &view.root,
                            body_width,
                            &self.icons,
                        );
                        cache.height = Some((body_width, height));
                        height
                    }
                };
                self.extensions.widget_size(
                    &self.active_widget,
                    Some(view),
                    widget_limit,
                    [fitted_width, Some(measured + capsule::BODY_BOTTOM)],
                )[1]
            } else {
                preferred_height
            };
        let minimum_body_height = (minimum.y - capsule::EXPANDED_BASE_HEIGHT).max(0.0);
        let widget_height = content_height.max(minimum_body_height.min(widget_limit[1]));
        let widget_title = format!(
            "[widget:{}] {}",
            self.active_widget.as_str().split('/').next().unwrap_or(""),
            self.extensions.widget_title(&self.active_widget)
        );
        WidgetFrame {
            ids: widget_ids,
            titles: widget_titles,
            title: widget_title,
            view: widget_view,
            width: widget_width,
            height: widget_height,
            content_height,
            limit: widget_limit,
        }
    }
}

pub(super) fn empty_widget_view() -> WidgetView {
    use crate::ui::declarative::*;
    let mut view = WidgetView::new(
        ViewNode::text("扩展当前没有内容", TextStyle::default()).color(ColorSpec::MutedText),
        [300.0, 76.0],
    );
    view.refresh_hint = RefreshHint::Static;
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimum_widget_dimensions_follow_the_screen() {
        assert_eq!(
            minimum_widget_size(egui::vec2(1440.0, 900.0)),
            egui::vec2(280.0, 160.0)
        );
        assert_eq!(
            minimum_widget_size(egui::vec2(2160.0, 1350.0)),
            egui::vec2(343.0, 240.0)
        );
    }

    #[test]
    fn large_screens_grow_gently_and_have_bounded_minimum_and_maximum_widths() {
        assert_eq!(width_range(1440.0), [280.0, 560.0]);
        let hd = width_range(1920.0);
        let qhd = width_range(2560.0);
        let uhd = width_range(3840.0);
        assert!(hd[0] > 280.0 && hd[1] > 560.0);
        assert!(qhd[0] >= hd[0] && qhd[1] >= hd[1]);
        assert_eq!(uhd, [350.0, 700.0]);
        assert!(uhd[0] < 3840.0 * 0.1);
    }
    #[test]
    fn small_screens_never_overflow_and_invalid_screen_sizes_use_reference_widths() {
        for screen in [320.0, 1024.0, 1440.0, 1920.0, 3840.0] {
            let [minimum, maximum] = width_range(screen);
            assert!(minimum <= maximum && maximum <= screen - 32.0);
        }
        assert_eq!(width_range(f32::NAN), width_range(1440.0));
    }
}
