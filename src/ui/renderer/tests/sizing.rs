use super::*;

#[test]
fn table_shares_column_widths_and_wraps_rows_inside_the_viewport() {
    with_ui(|ui, icons| {
        let details = "The parcel has arrived at the local sorting facility. ".repeat(5);
        let table = Table {
            row_menus: Vec::new(),
            columns: vec![
                TableColumn::new("Status", 1.0),
                TableColumn::new("Details", 3.0),
            ],
            rows: vec![
                vec![ViewNode::text("In transit", TextStyle::default())],
                vec![
                    ViewNode::text("In transit", TextStyle::default()),
                    ViewNode::text(
                        details,
                        TextStyle {
                            wrap: true,
                            ..Default::default()
                        },
                    ),
                ],
            ],
        };
        let mut renderer = Renderer::new(ui, icons);
        let wide = renderer.table(ui, &table, 400.0, 1);
        let narrow = renderer.table(ui, &table, 220.0, 1);
        assert_eq!(wide.columns, vec![92.5, 277.5]);
        assert_eq!(narrow.columns, vec![47.5, 142.5]);
        assert_eq!(wide.rows[0], narrow.rows[0]);
        assert!(narrow.rows[1] > wide.rows[1]);
        let node = ViewNode::new(Node::Table(table));
        assert_eq!(content_width(ui.ctx(), &node, 400.0, icons), 400.0);
        let short_table = ViewNode::new(Node::Table(Table {
            row_menus: Vec::new(),
            columns: vec![TableColumn::new("Status", 1.0)],
            rows: vec![vec![ViewNode::text("Ready", TextStyle::default())]],
        }));
        assert!((20.0..200.0).contains(&content_width(ui.ctx(), &short_table, 1080.0, icons)));
        let size = renderer.in_cell(
            ui,
            &node,
            vec2(220.0, 0.0),
            [Align::Stretch, Align::Start],
            0,
        );
        assert_eq!(size.x, 220.0);
        assert_eq!(
            size.y,
            layout::TABLE_HEADER_HEIGHT + narrow.rows.iter().sum::<f32>()
        );
    });
}

#[test]
fn grid_reserves_spans_and_uses_mixed_tracks() {
    with_ui(|ui, icons| {
        let mut span = spacer(Size::Auto, Size::Auto);
        span.placement = Placement {
            column: Some(1),
            row: Some(0),
            column_span: 2,
            row_span: 2,
        };
        let mut grid = Grid::new(Columns::Tracks(vec![
            Track::Fixed(44.0),
            Track::Fraction(1.0),
            Track::Fraction(2.0),
        ]));
        grid.rows = vec![Track::Fixed(24.0), Track::Fixed(30.0)];
        grid.column_gap = Some(4.0);
        grid.row_gap = Some(3.0);
        let node = ViewNode::new(Node::Grid(
            grid,
            vec![
                spacer(Size::Auto, Size::Auto),
                span,
                spacer(Size::Auto, Size::Auto),
            ],
        ));
        let layout = Renderer::new(ui, icons)
            .layout(ui, &node, vec2(172.0, 90.0), 1)
            .unwrap();
        let cells = layout.cells;
        assert_eq!(
            cells[0].1,
            Rect::from_min_size(Pos2::ZERO, vec2(44.0, 24.0))
        );
        assert_eq!(
            cells[1].1,
            Rect::from_min_size(pos2(48.0, 0.0), vec2(124.0, 57.0))
        );
        assert_eq!(
            cells[2].1,
            Rect::from_min_size(pos2(0.0, 27.0), vec2(44.0, 30.0))
        );
    });
}

#[test]
fn calendar_grid_stretches_each_day_to_shared_column_width_and_week_height() {
    with_ui(|ui, icons| {
        let tile = |label: &'static str| {
            let content = ViewNode::column(
                vec![ViewNode::text(
                    label,
                    TextStyle {
                        wrap: true,
                        ..Default::default()
                    },
                )
                .sized(Size::Fill(1.0), Size::Auto)],
                Flow::default(),
            )
            .sized(Size::Fill(1.0), Size::Auto);
            let mut area = ViewNode::new(Node::ActionArea {
                action: Action::Custom("select-day".into()),
                label: label.into(),
                content: Box::new(content),
                context_menu: None,
            })
            .sized(Size::Fill(1.0), Size::Auto);
            area.size.min_height = Some(54.0);
            area.style.padding = [5.0, 9.0, 5.0, 8.0];
            area.style.normal.background = Some(ColorSpec::Surface);
            area
        };
        let mut days = vec![tile("15"); 14];
        days[3] = tile("Thanksgiving\nDay\nCelebration\n2026");
        // Seven weekday columns need not have equal widths; the long
        // holiday only widens its own column, while every week stays aligned.
        let column_widths = [54.0, 54.0, 75.0, 108.0, 54.0, 54.0, 54.0];
        let mut grid = Grid::new(Columns::Tracks(
            column_widths.into_iter().map(Track::Fixed).collect(),
        ));
        grid.rows = vec![Track::Auto; 2];
        grid.column_gap = Some(6.0);
        grid.row_gap = Some(6.0);
        let node = ViewNode::new(Node::Grid(grid, days));
        let result = Renderer::new(ui, icons)
            .layout(ui, &node, vec2(840.0, 450.0), 1)
            .unwrap();
        assert_eq!(result.cells.len(), 14);
        let first_week = &result.cells[..7];
        let second_week = &result.cells[7..14];
        let first_height = first_week[0].1.height();
        let second_height = second_week[0].1.height();
        assert!(
            first_height > second_height,
            "the longest holiday must expand every day in that week"
        );
        for week in [first_week, second_week] {
            let height = week[0].1.height();
            for (_, rect) in week {
                assert!((rect.height() - height).abs() < 0.01);
                let col = week
                    .iter()
                    .position(|(_, other)| other == rect)
                    .expect("the day belongs to a weekday column");
                assert!((rect.width() - column_widths[col]).abs() < 0.01);
            }
        }
        assert!(first_week[3].1.width() > first_week[0].1.width());
        for column in 0..7 {
            let upper = first_week[column].1;
            let lower = second_week[column].1;
            assert!((upper.left() - lower.left()).abs() < 0.01);
            assert!((upper.width() - lower.width()).abs() < 0.01);
        }
    });
}

#[test]
fn autofit_reflows_and_column_first_fills_down() {
    with_ui(|ui, icons| {
        let mut layout = Renderer::new(ui, icons);
        let mut grid = Grid::new(Columns::AutoFit {
            min_item_width: 50.0,
            max_columns: 3,
        });
        grid.column_gap = Some(4.0);
        grid.row_gap = Some(2.0);
        let tiles = vec![spacer(Size::Auto, Size::Fixed(20.0)); 3];
        let node = ViewNode::new(Node::Grid(grid.clone(), tiles.clone()));
        for (available, expected) in [(162.0, 20.0), (110.0, 42.0), (55.0, 64.0)] {
            let result = layout.layout(ui, &node, vec2(available, 100.0), 1).unwrap();
            assert_eq!(result.size.y, expected);
        }
        grid.auto_flow = AutoFlow::Column;
        grid.rows = vec![Track::Fixed(20.0); 2];
        let node = ViewNode::new(Node::Grid(grid, tiles));
        let result = layout.layout(ui, &node, vec2(104.0, 100.0), 1).unwrap();
        assert_eq!(result.cells[1].1.min, pos2(0.0, 22.0));
        assert_eq!(result.cells[2].1.min, pos2(54.0, 0.0));
    });
}

#[test]
fn fill_ratios_redistribute_at_max_and_wrap_applies_line_gap() {
    with_ui(|ui, icons| {
        let mut capped = spacer(Size::Fill(1.0), Size::Fixed(15.0));
        capped.size.max_width = Some(20.0);
        let node = ViewNode::row(
            vec![
                capped,
                spacer(Size::Fill(2.0), Size::Fixed(15.0)),
                spacer(Size::Percent(0.25), Size::Fixed(15.0)),
            ],
            Flow {
                gap: Some(4.0),
                ..Default::default()
            },
        );
        let mut renderer = Renderer::new(ui, icons);
        let result = renderer.layout(ui, &node, vec2(160.0, 30.0), 1).unwrap();
        assert_eq!(result.cells[0].1.width(), 20.0);
        assert_eq!(result.cells[1].1.width(), 92.0);
        assert_eq!(result.cells[2].1.width(), 40.0);

        let node = ViewNode::new(Node::Wrap(
            Flow {
                gap: Some(2.0),
                line_gap: Some(8.0),
                ..Default::default()
            },
            vec![spacer(Size::Fixed(46.0), Size::Fixed(12.0)); 3],
        ));
        let result = renderer.layout(ui, &node, vec2(100.0, 60.0), 1).unwrap();
        assert_eq!(result.cells[2].1.min, pos2(0.0, 20.0));
    });
}

#[test]
fn stack_anchors_size_constrained_children_and_insets_clip() {
    with_ui(|ui, icons| {
        let mut tile = spacer(
            Size::MinMax {
                min: 24.0,
                max: 64.0,
            },
            Size::Percent(0.5),
        );
        tile.size.aspect_ratio = Some(2.0);
        let node = ViewNode::new(Node::Stack([Align::End, Align::Center], vec![tile]));
        let result = Renderer::new(ui, icons)
            .layout(ui, &node, vec2(100.0, 48.0), 1)
            .unwrap();
        assert_eq!(
            result.cells[0].1,
            Rect::from_min_size(pos2(52.0, 12.0), vec2(48.0, 24.0))
        );
        let rect = layout::inset(Rect::from_min_size(Pos2::ZERO, vec2(10.0, 8.0)), [20.0; 4]);
        assert_eq!(rect.size(), Vec2::ZERO);
    });
}

#[test]
fn vertical_scroll_reveals_items_outside_the_original_viewport() {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    let source = ExtensionId::builtin("test.scrolling");
    let root = ViewNode::column(
        (1..=6)
            .map(|i| {
                ViewNode::text(format!("entry {i}"), TextStyle::default())
                    .sized(Size::Fixed(80.0), Size::Fixed(25.0))
            })
            .collect(),
        Flow {
            gap: Some(0.0),
            ..Default::default()
        },
    )
    .sized(Size::Fill(1.0), Size::Fill(1.0));
    let mut view = WidgetView::new(root, [100.0, 45.0]);
    view.bounds.overflow = Overflow::Scroll(ScrollAxes::Vertical);
    let area = Rect::from_min_size(pos2(25.0, 25.0), vec2(100.0, 45.0));
    let draw = |events| {
        let out = context.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show_widget(ui, area, &source, &view, &icons, 1.0);
                });
            },
        );
        out.shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::Text(shape) => Some(shape.galley.job.text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let point = area.center();
    let initial = draw(vec![Event::PointerMoved(point)]);
    assert!(initial.iter().any(|text| text == "entry 1"));
    assert!(!initial.iter().any(|text| text == "entry 6"));
    let mut visible = Vec::new();
    for _ in 0..6 {
        visible = draw(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -60.0),
            modifiers: Modifiers::NONE,
        }]);
    }
    assert!(visible.iter().any(|text| text == "entry 6"), "{visible:?}");
    assert!(!visible.iter().any(|text| text == "entry 1"));
}

#[test]
fn content_height_grows_for_wrapped_text_and_additional_rows() {
    with_ui(|ui, icons| {
        let label = ViewNode::text(
            "A longer notification or widget label that can wrap onto several lines",
            TextStyle {
                wrap: true,
                ..TextStyle::default()
            },
        )
        .sized(Size::Fill(1.0), Size::Auto);
        let flow = Flow {
            gap: Some(5.0),
            ..Default::default()
        };
        let single = ViewNode::column(vec![label.clone()], flow);
        let double = ViewNode::column(vec![label.clone(), label], flow);
        let wide = content_height(ui.ctx(), &single, 260.0, icons);
        let narrow = content_height(ui.ctx(), &single, 120.0, icons);
        assert!(narrow > wide);
        assert_eq!(
            content_height(ui.ctx(), &double, 120.0, icons),
            2.0 * narrow + 5.0
        );
    });
}

#[test]
fn reader_sidebars_fill_height_and_keep_the_footer_inside_at_multiple_sizes() {
    let views: Vec<_> = crate::builtins::runtimes()
        .into_iter()
        .filter_map(|extension| match extension.descriptor().id.as_str() {
            "builtin.rss" => extension.widget_view(&ExtensionId::builtin("builtin.rss/reader")),
            "builtin.mail" => extension.widget_view(&ExtensionId::builtin("builtin.mail/inbox")),
            _ => None,
        })
        .collect();
    assert_eq!(views.len(), 2);
    with_ui(|ui, icons| {
        for view in views {
            let row = match &view.root.kind {
                Node::Column(_, children) => children.last().unwrap(),
                _ => &view.root,
            };
            let Node::Row(_, children) = &row.kind else {
                panic!("reader must have two columns")
            };
            for available in [vec2(500.0, 300.0), vec2(720.0, 450.0), vec2(900.0, 720.0)] {
                let mut renderer = Renderer::new(ui, icons);
                let columns = renderer.layout(ui, row, available, 0).unwrap();
                let left = columns.cells[0].1;
                let right = columns.cells[1].1;
                assert_eq!(left.height(), available.y);
                assert!(right.left() >= left.right() + 9.0);
                assert!(right.right() <= available.x + 0.01);
                let sidebar = &children[0];
                let inner = layout::inset(
                    Rect::from_min_size(Pos2::ZERO, left.size()),
                    sidebar.style.padding,
                );
                let rows = renderer.layout(ui, sidebar, inner.size(), 1).unwrap();
                let footer = rows.cells.last().unwrap().1;
                assert!((footer.bottom() - inner.height()).abs() < 0.01);
                assert!(rows.cells[1].1.bottom() < footer.top());
            }
        }
    });
}
