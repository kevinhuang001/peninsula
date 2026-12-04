use super::*;

#[test]
fn readable_holiday_labels_break_between_english_words() {
    assert_eq!(
        festival_lines(&["Thanksgiving Day".into()]),
        "Thanksgiving\nDay"
    );
    assert_eq!(
        festival_lines(&["Veterans Day".into(), "Observance".into()]),
        "Veterans\nDay\nObservance"
    );
    assert_eq!(festival_lines(&["春节".into()]), "春节");
}

#[test]
fn holiday_only_widens_its_own_weekday_column() {
    let locale = CalendarSettings {
        country: "US".into(),
        region: "US-NY".into(),
        show_lunar: false,
    };
    let november = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    let columns = calendar_column_widths(november, &locale);
    // Thanksgiving is a Thursday; Veterans Day is a Wednesday.
    assert!(columns[3] > columns[0], "Thursday must fit Thanksgiving");
    assert!(columns[2] > columns[0], "Wednesday must fit Veterans Day");
    assert!(columns[3] >= estimated_label_width("Thanksgiving") + LABEL_HORIZONTAL_PADDING);
    assert!(columns.iter().any(|&column| column == MIN_DAY_COLUMN_WIDTH));
    let width = preferred_calendar_width(november, &locale);
    assert!(width > 420.0);
    assert!(
        width < 650.0,
        "only the columns that need space should grow"
    );

    let mut ext = CalendarExtension::default();
    ext.settings = locale;
    ext.month = Some(november);
    let view = build(&ext);
    assert_eq!(view.preferred_size[0], width);
    let Node::Column(_, content) = &view.root.kind else {
        panic!("calendar widget must be a column");
    };
    for index in [1, 2] {
        let Node::Grid(grid, _) = &content[index].kind else {
            panic!("weekday labels and dates must both use the same grid");
        };
        assert_eq!(
            grid.columns,
            Columns::Tracks(columns.into_iter().map(Track::Fixed).collect())
        );
    }
    assert!(view.bounds.resizable);
}

#[test]
fn long_holiday_wraps_and_expands_its_date_cell() {
    let subtitle = wrapped_festival(
        "International Very Long Public Holiday".into(),
        ColorSpec::Warning,
    );
    assert_eq!(subtitle.size.width, Size::Fill(1.0));
    assert_eq!(subtitle.size.height, Size::Auto);
    let Node::Text { text_style, .. } = &subtitle.kind else {
        panic!("festival subtitle must remain a text node");
    };
    assert!(text_style.wrap);
    assert_eq!(text_style.max_lines, None);
    let date = NaiveDate::from_ymd_opt(2026, 2, 17).unwrap();
    let cell = day_cell(date, date, date, &CalendarSettings::default(), true);
    assert_eq!(cell.size.height, Size::Auto);
    let Node::ActionArea { content, .. } = &cell.kind else {
        panic!("calendar days must remain individually selectable");
    };
    assert!(matches!(content.size.height, Size::Auto));
    assert_eq!(cell.size.width, Size::Fill(1.0));
    assert_eq!(cell.size.height, Size::Auto);
    assert_eq!(cell.size.min_height, Some(34.0));
    assert!(cell.style.normal.background.is_some());
}

#[test]
fn regular_dates_skip_empty_subtitle_and_holidays_keep_dynamic_height() {
    let locale = CalendarSettings {
        country: "US".into(),
        region: "US-NY".into(),
        show_lunar: false,
    };
    let regular = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
    let ordinary = day_cell(regular, regular, regular, &locale, true);
    let Node::ActionArea { content, .. } = &ordinary.kind else {
        panic!("normal day should be an ActionArea");
    };
    let Node::Column(_, lines) = &content.kind else {
        panic!("normal day should hold a column");
    };
    assert_eq!(lines.len(), 1, "blank subtitles must not reserve height");
    assert_eq!(ordinary.size.min_height, Some(34.0));

    let holiday = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
    let festival = day_cell(holiday, regular, regular, &locale, true);
    let Node::ActionArea { content, .. } = &festival.kind else {
        panic!("holiday should be an ActionArea");
    };
    let Node::Column(_, lines) = &content.kind else {
        panic!("holiday should hold a column");
    };
    assert_eq!(lines.len(), 2, "holiday subtitle remains visible");
    assert_eq!(festival.size.height, Size::Auto);
}

#[test]
fn widget_has_capsule_navigation_and_complete_month_grid_only() {
    let extension = CalendarExtension::default();
    let widget = build(&extension);
    let Node::Column(_, children) = &widget.root.kind else {
        panic!("month root must be a column");
    };
    assert_eq!(children.len(), 3); // header, weekdays, calendar only
    let Node::Row(_, header) = &children[0].kind else {
        panic!("calendar header is a row");
    };
    assert_eq!(header.len(), 3); // month, spacer, grouped navigation
    let Node::Row(_, actions) = &header[2].kind else {
        panic!("calendar navigation stays together");
    };
    assert_eq!(actions.len(), 3);
    let Node::Grid(grid, cells) = &children[2].kind else {
        panic!("the month is a grid");
    };
    let Columns::Tracks(columns) = &grid.columns else {
        panic!("calendar needs seven shared columns");
    };
    let month = extension
        .month
        .unwrap_or_else(|| model::start_month(extension.settings.today()));
    let desired = calendar_column_widths(month, &extension.settings);
    assert_eq!(
        columns,
        &desired.into_iter().map(Track::Fixed).collect::<Vec<_>>()
    );
    assert_eq!(columns.len(), 7);
    assert_eq!(grid.rows, vec![Track::Auto; cells.len() / 7]);
    for week in cells.chunks(7) {
        assert_eq!(week.len(), 7);
        for cell in week {
            assert_eq!(cell.size.width, Size::Fill(1.0));
            assert_eq!(cell.size.height, Size::Auto);
            assert!(cell.style.normal.background.is_some());
        }
    }
    assert!(widget.bounds.fit_height);
    assert_eq!(widget.bounds.min[1], 280.0);
    assert_eq!(widget.bounds.max[1], None);
}

#[test]
fn adjacent_month_days_are_dimmed_but_selectable() {
    let date = NaiveDate::from_ymd_opt(2026, 10, 26).unwrap();
    let cell = day_cell(date, date, date, &CalendarSettings::default(), false);
    let Node::ActionArea {
        action, content, ..
    } = &cell.kind
    else {
        panic!("adjacent month day needs an action");
    };
    assert_eq!(action, &Action::Custom("calendar:select:2026-10-26".into()));
    let Node::Column(_, children) = &content.kind else {
        panic!("date cell content is a column");
    };
    // Adjacent-month days have no subtitle, so there is no empty line box.
    assert_eq!(children.len(), 1);
    assert_eq!(cell.size.min_height, Some(34.0));
}
