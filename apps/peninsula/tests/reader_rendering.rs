use eframe::egui::{self, vec2, Pos2, Rect, Ui};
use peninsula_contracts::{view::Node, ExtensionId};
use peninsula_ui::{assets::icons::Icons, renderer::test_support};

fn with_ui(test: impl FnOnce(&mut Ui, &Icons)) {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    let mut test = Some(test);
    let _ = context.run(egui::RawInput::default(), |context| {
        egui::CentralPanel::default().show(context, |ui| test.take().unwrap()(ui, &icons));
    });
}

#[test]
fn reader_sidebars_fill_height_and_keep_the_footer_inside_at_multiple_sizes() {
    let views: Vec<_> = peninsula_builtins::runtimes()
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
                let columns = test_support::layout_cells(ui, icons, row, available, 0);
                let left = columns[0];
                let right = columns[1];
                assert_eq!(left.height(), available.y);
                assert!(right.left() >= left.right() + 9.0);
                assert!(right.right() <= available.x + 0.01);
                let sidebar = &children[0];
                let inner = test_support::inset(
                    Rect::from_min_size(Pos2::ZERO, left.size()),
                    sidebar.style.padding,
                );
                let rows = test_support::layout_cells(ui, icons, sidebar, inner.size(), 1);
                let footer = rows.last().unwrap();
                assert!((footer.bottom() - inner.height()).abs() < 0.01);
                assert!(rows[1].bottom() < footer.top());
            }
        }
    });
}
