use super::{
    holiday,
    model::{self, CalendarSettings},
    CalendarExtension,
};
use chrono::{Datelike, NaiveDate};
use peninsula_contracts::view::*;
use peninsula_contracts::{Action, WidgetView};

fn text(value: impl Into<String>, size: f32, color: ColorSpec, bold: bool) -> ViewNode {
    ViewNode::text(
        value,
        TextStyle {
            font_size: FontSize::Relative(size / 12.0),
            font_weight: if bold {
                FontWeight::Bold
            } else {
                FontWeight::Normal
            },
            align: Align::Center,
            wrap: false,
            ..Default::default()
        },
    )
    .color(color)
}

fn festival_lines(names: &[String]) -> String {
    // Keep English words intact where a date cell can fit them; the renderer
    // still wraps an individual word if the window is especially narrow.
    names
        .iter()
        .map(|name| {
            if name.chars().any(|ch| ch.is_ascii_alphabetic()) {
                name.split_whitespace().collect::<Vec<_>>().join("\n")
            } else {
                name.clone()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Date columns size independently: the longest word in a Thursday
/// holiday must not make Monday, Tuesday, etc. wider as well.
/// The seven tracks and their preferred overall width use the SAME measurements.
const MIN_DAY_COLUMN_WIDTH: f32 = 54.0;
const LATIN_CHAR_WIDTH: f32 = 7.5;
const WIDE_CHAR_WIDTH: f32 = 10.5;
const LABEL_HORIZONTAL_PADDING: f32 = 12.0;
const CALENDAR_GAP: f32 = 6.0;
const CALENDAR_SIDE_PADDING: f32 = 20.0;
const CAPSULE_SIDES: f32 = 44.0;

fn estimated_label_width(word: &str) -> f32 {
    word.chars()
        .map(|ch| {
            if ch.is_ascii() {
                LATIN_CHAR_WIDTH
            } else {
                WIDE_CHAR_WIDTH
            }
        })
        .sum()
}

/// One width for each weekday column, based on the longest label that
/// actually appears in THAT column during the displayed month.
fn calendar_column_widths(month: NaiveDate, settings: &CalendarSettings) -> [f32; 7] {
    let mut columns = [MIN_DAY_COLUMN_WIDTH; 7];
    for (slot, (day, in_month)) in model::visible_grid_dates(month).into_iter().enumerate() {
        if !in_month {
            continue;
        }
        let festivals = holiday::festivals(day, settings);
        let required = if festivals.is_empty() {
            if settings.lunar_enabled() {
                holiday::chinese_lunar_label(day)
                    .map(|label| estimated_label_width(&label))
                    .unwrap_or(0.0)
            } else {
                0.0
            }
        } else {
            festivals
                .iter()
                .flat_map(|name| name.split_whitespace())
                .map(estimated_label_width)
                .fold(0.0_f32, f32::max)
        };
        columns[slot % 7] = columns[slot % 7].max(required + LABEL_HORIZONTAL_PADDING);
    }
    columns.map(f32::ceil)
}

fn calendar_content_width(columns: &[f32; 7]) -> f32 {
    columns.iter().sum::<f32>() + CALENDAR_GAP * 6.0 + CALENDAR_SIDE_PADDING + CAPSULE_SIDES
}

#[cfg(test)]
fn preferred_calendar_width(month: NaiveDate, settings: &CalendarSettings) -> f32 {
    calendar_content_width(&calendar_column_widths(month, settings)).ceil()
}

fn wrapped_festival(name: String, color: ColorSpec) -> ViewNode {
    ViewNode::text(
        name,
        TextStyle {
            font_size: FontSize::Relative(0.75),
            font_weight: FontWeight::Bold,
            align: Align::Center,
            line_height: Some(12.5),
            wrap: true,
            max_lines: None,
            ..Default::default()
        },
    )
    .color(color)
    .sized(Size::Fill(1.0), Size::Auto)
}

fn column(children: Vec<ViewNode>, gap: f32) -> ViewNode {
    ViewNode::column(
        children,
        Flow {
            gap: Some(gap),
            align: Align::Stretch,
            ..Default::default()
        },
    )
    .sized(Size::Fill(1.0), Size::Auto)
}

fn button(label: &str, action: &str) -> ViewNode {
    let mut node = ViewNode::subtle_button(label, Action::Custom(action.into())).sized(
        Size::Fixed(if label == "今天" { 48.0 } else { 30.0 }),
        Size::Fixed(30.0),
    );
    node.style.normal.background = Some(ColorSpec::SurfaceVariant);
    node.style.normal.border_color = Some(ColorSpec::Border);
    node.style.normal.border_width = Some(1.0);
    node.style.normal.corner_radius = Some(9.0);
    node
}

fn weekday_cell(label: &str, weekend: bool) -> ViewNode {
    let mut node = text(
        label,
        10.5,
        if weekend {
            ColorSpec::Accent
        } else {
            ColorSpec::SecondaryText
        },
        true,
    )
    .sized(Size::Fill(1.0), Size::Fixed(24.0));
    node.style.normal.background = Some(ColorSpec::SurfaceVariant);
    node.style.normal.corner_radius = Some(8.0);
    node.style.padding = [2.0, 5.0, 2.0, 5.0];
    node
}

fn day_cell(
    day: NaiveDate,
    today: NaiveDate,
    chosen: NaiveDate,
    locale: &CalendarSettings,
    in_month: bool,
) -> ViewNode {
    let festivals = if in_month {
        holiday::festivals(day, locale)
    } else {
        vec![]
    };
    let selected = day == chosen && in_month;
    let is_today = day == today;
    // A holiday fully replaces the lunar subtitle. Outside-month dates are
    // intentionally quiet so the current month remains the focal point.
    let subtitle = if !festivals.is_empty() {
        festival_lines(&festivals)
    } else if in_month && locale.lunar_enabled() {
        holiday::chinese_lunar_label(day).unwrap_or_default()
    } else {
        String::new()
    };
    // Omit empty subtitle text: even an empty Text node consumes one line
    // box, making every ordinary day unnecessarily tall.
    let mut lines = vec![text(
        day.day().to_string(),
        14.0,
        if selected {
            ColorSpec::OnAccent
        } else if !in_month {
            ColorSpec::MutedText
        } else if is_today {
            ColorSpec::Accent
        } else {
            ColorSpec::PrimaryText
        },
        true,
    )];
    if !subtitle.is_empty() {
        lines.push(wrapped_festival(
            subtitle,
            if selected {
                ColorSpec::OnAccent
            } else if !festivals.is_empty() {
                ColorSpec::Warning
            } else {
                ColorSpec::SecondaryText
            },
        ));
    }
    // The ActionArea itself owns the background and fills the tallest row.
    let content = column(lines, 3.0);

    let mut cell = ViewNode::new(Node::ActionArea {
        action: Action::Custom(format!("calendar:select:{}", day.format("%Y-%m-%d"))),
        label: format!("{} {}", day, festivals.join("、")),
        content: Box::new(content),
        context_menu: None,
    })
    .sized(Size::Fill(1.0), Size::Auto);
    cell.style.padding = [5.0, 6.0, 5.0, 5.0];
    cell.size.min_height = Some(34.0);
    cell.style.normal.background = Some(if selected {
        ColorSpec::Accent
    } else if is_today {
        ColorSpec::AccentSubtle
    } else if in_month {
        ColorSpec::Surface
    } else {
        ColorSpec::SurfaceVariant
    });
    cell.style.normal.corner_radius = Some(10.0);
    cell.style.normal.border_color = Some(if selected || is_today {
        ColorSpec::Accent
    } else {
        ColorSpec::Border
    });
    cell.style.normal.border_width = Some(if selected || is_today { 1.35 } else { 0.6 });
    cell.style.hovered.border_color = Some(ColorSpec::Accent);
    cell.style.hovered.border_width = Some(1.0);
    cell
}

pub(super) fn build(calendar: &CalendarExtension) -> WidgetView {
    let locale = &calendar.settings;
    let today = locale.today();
    let shown = calendar.month.unwrap_or_else(|| model::start_month(today));
    let selected = calendar.selected.unwrap_or(today);
    let month_label = if locale.country == "CN" {
        format!("{} 年 {} 月", shown.year(), shown.month())
    } else {
        format!("{} / {:02}", shown.year(), shown.month())
    };

    // Keep navigation as one capsule action group on the right. The flexible
    // spacer takes the available width, rather than spreading all 4 elements.
    let controls = ViewNode::row(
        vec![
            button("‹", "calendar:previous"),
            button("今天", "calendar:today"),
            button("›", "calendar:next"),
        ],
        Flow {
            gap: Some(5.0),
            align: Align::Center,
            ..Default::default()
        },
    );
    let spacer = ViewNode::new(Node::Spacer).sized(Size::Fill(1.0), Size::Fixed(1.0));
    let header = ViewNode::row(
        vec![
            text(month_label, 21.0, ColorSpec::PrimaryText, true),
            spacer,
            controls,
        ],
        Flow {
            gap: Some(8.0),
            align: Align::Center,
            justify: Justify::Start,
            ..Default::default()
        },
    )
    .sized(Size::Fill(1.0), Size::Fixed(40.0));

    // Both the weekday header and day grid share the very same measured
    // column tracks. A long Thursday label widens ONLY Thursday's column.
    let column_widths = calendar_column_widths(shown, locale);
    let mut grid = Grid::new(Columns::Tracks(
        column_widths.into_iter().map(Track::Fixed).collect(),
    ));
    grid.column_gap = Some(CALENDAR_GAP);
    grid.row_gap = Some(4.0);
    let weekdays = ["一", "二", "三", "四", "五", "六", "日"]
        .into_iter()
        .enumerate()
        .map(|(index, label)| weekday_cell(label, index >= 5))
        .collect::<Vec<_>>();
    let weekday_grid =
        ViewNode::new(Node::Grid(grid.clone(), weekdays)).sized(Size::Fill(1.0), Size::Fixed(24.0));

    let cells = model::visible_grid_dates(shown)
        .into_iter()
        .map(|(day, in_month)| day_cell(day, today, selected, locale, in_month))
        .collect::<Vec<_>>();
    // Each column has its own content-based Fixed width; every day in that
    // column shares it. Each week uses a separate Auto height determined by
    // its tallest day. No other week is enlarged by a multi-line festival.
    grid.rows = vec![Track::Auto; cells.len() / 7];
    let calendar_grid = ViewNode::new(Node::Grid(grid, cells)).sized(Size::Fill(1.0), Size::Auto);

    let mut root = column(vec![header, weekday_grid, calendar_grid], 7.0);
    root.style.padding = [10.0, 10.0, 10.0, 10.0];
    let requested_width = calendar_content_width(&column_widths).ceil();
    let mut widget = WidgetView::new(root, [requested_width, 320.0]);
    widget.bounds = WidgetBounds {
        min: [420.0, 280.0],
        max: [Some(1050.0), None],
        resizable: true,
        fit_height: true,
        overflow: Overflow::Scroll(ScrollAxes::Vertical),
        ..Default::default()
    };
    widget
}

#[cfg(test)]
mod tests;
