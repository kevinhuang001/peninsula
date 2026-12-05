use super::*;

#[test]
fn text_input_routes_edits_to_its_extension_and_retains_keyboard_focus() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let source = ExtensionId::builtin("test.text-input");
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(260.0, 30.0));
    let view = WidgetView::new(
        ViewNode::new(Node::TextInput {
            key: "feed-url".into(),
            value: String::new(),
            hint: "RSS URL".into(),
        })
        .sized(Size::Fill(1.0), Size::Fixed(30.0)),
        [260.0, 30.0],
    );
    let frame = |events| {
        let mut result = None;
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    result = show_widget(ui, rect, &source, &view, &icons, 1.0);
                });
            },
        );
        result
    };
    frame(vec![]);
    frame(vec![Event::PointerMoved(rect.center())]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos: rect.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    let result = frame(vec![Event::Text("https://example.com/rss".into())]).unwrap();
    assert_eq!(result.source_extension_id, source);
    assert_eq!(
        result.action,
        Action::SetText {
            key: "feed-url".into(),
            value: "https://example.com/rss".into()
        }
    );
    assert!(ctx.wants_keyboard_input());
}

#[test]
fn password_input_masks_the_painted_value_and_routes_unmasked_edits() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let source = ExtensionId::builtin("test.password-input");
    let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(260.0, 30.0));
    let view = WidgetView::new(
        ViewNode::new(Node::PasswordInput {
            key: "password".into(),
            value: "example".into(),
            hint: "Password".into(),
        })
        .sized(Size::Fill(1.0), Size::Fixed(30.0)),
        [260.0, 30.0],
    );
    let frame = |events| {
        let mut result = None;
        let output = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    result = show_widget(ui, rect, &source, &view, &icons, 1.0);
                });
            },
        );
        let text: Vec<_> = output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(text.iter().all(|line| !line.contains("example")));
        assert!(text
            .iter()
            .any(|line| line == "•••••••" || line == "••••••••"));
        result
    };
    frame(vec![]);
    frame(vec![Event::PointerMoved(rect.center())]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos: rect.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    let result = frame(vec![Event::Text("!".into())]).unwrap();
    assert_eq!(result.source_extension_id, source);
    assert_eq!(
        result.action,
        Action::SetText {
            key: "password".into(),
            value: "example!".into()
        }
    );
}

#[test]
fn table_context_menu_keeps_its_target_when_rows_are_reordered() {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    let source = ExtensionId::builtin("test.widget");
    let rect = Rect::from_min_size(pos2(30.0, 30.0), vec2(180.0, 100.0));
    let frame = |events, names: [&str; 2]| {
        let table = Table {
            columns: vec![TableColumn::new("Application", 1.0)],
            rows: names
                .iter()
                .map(|name| vec![ViewNode::text(*name, TextStyle::default())])
                .collect(),
            row_menus: names
                .iter()
                .map(|name| {
                    Some(TableRowMenu {
                        title: (*name).into(),
                        label: "End program".into(),
                        action: Action::Custom((*name).into()),
                    })
                })
                .collect(),
        };
        let view = WidgetView::new(ViewNode::new(Node::Table(table)), [180.0, 100.0]);
        let mut result = None;
        let _ = context.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let capsule =
                        ui.interact(rect.expand(4.0), Id::new("capsule"), egui::Sense::click());
                    let action = show_widget(ui, rect, &source, &view, &icons, 1.0);
                    context_menu(&capsule, |ui| {
                        ui.label("Exit capsule");
                        false
                    });
                    result = Some((action.map(|action| action.action), context_menu_rect(ctx)));
                });
            },
        );
        result.unwrap()
    };

    let click = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let row = pos2(
        rect.left() + 12.0,
        rect.top() + layout::TABLE_HEADER_HEIGHT + 8.0,
    );
    let order = ["Firefox", "Code"];
    assert_eq!(frame(vec![Event::PointerMoved(row)], order), (None, None));
    frame(vec![click(row, PointerButton::Secondary, true)], order);
    assert_eq!(
        frame(vec![click(row, PointerButton::Secondary, false)], order).0,
        None
    );
    let reversed = ["Code", "Firefox"];
    let menu = frame(vec![], reversed).1.unwrap();
    let button = pos2(menu.center().x, menu.bottom() - 12.0);
    frame(vec![Event::PointerMoved(button)], reversed);
    frame(vec![click(button, PointerButton::Primary, true)], reversed);
    assert_eq!(
        frame(vec![click(button, PointerButton::Primary, false)], reversed),
        (Some(Action::Custom("Firefox".into())), None)
    );
}

#[test]
fn sidebar_context_menu_deletes_the_right_clicked_item_after_reordering() {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    let source = ExtensionId::builtin("test.widget");
    let rect = Rect::from_min_size(pos2(30.0, 30.0), vec2(180.0, 100.0));
    let frame = |events, names: [&str; 2]| {
        let rows = names
            .iter()
            .map(|name| {
                let mut row = ViewNode::new(Node::ActionArea {
                    action: Action::Select((*name).into()),
                    label: (*name).into(),
                    content: Box::new(ViewNode::text(*name, TextStyle::default())),
                    context_menu: Some(ContextMenuAction {
                        title: (*name).into(),
                        label: "Delete".into(),
                        action: Action::Custom((*name).into()),
                    }),
                })
                .sized(Size::Fill(1.0), Size::Fixed(34.0));
                row.key = Some((*name).into());
                row
            })
            .collect();
        let view = WidgetView::new(
            ViewNode::column(
                rows,
                Flow {
                    gap: Some(5.0),
                    ..Default::default()
                },
            ),
            [180.0, 100.0],
        );
        let mut result = None;
        let _ = context.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let capsule =
                        ui.interact(rect.expand(4.0), Id::new("capsule"), egui::Sense::click());
                    let action = show_widget(ui, rect, &source, &view, &icons, 1.0);
                    context_menu(&capsule, |ui| {
                        ui.label("Exit capsule");
                        false
                    });
                    result = Some((action.map(|action| action.action), context_menu_rect(ctx)));
                });
            },
        );
        result.unwrap()
    };

    let click = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let row = pos2(rect.left() + 12.0, rect.top() + 8.0);
    let order = ["Firefox", "Code"];
    assert_eq!(frame(vec![Event::PointerMoved(row)], order), (None, None));
    frame(vec![click(row, PointerButton::Secondary, true)], order);
    assert_eq!(
        frame(vec![click(row, PointerButton::Secondary, false)], order).0,
        None
    );
    let reversed = ["Code", "Firefox"];
    let menu = frame(vec![], reversed).1.unwrap();
    let button = pos2(menu.center().x, menu.bottom() - 12.0);
    frame(vec![Event::PointerMoved(button)], reversed);
    frame(vec![click(button, PointerButton::Primary, true)], reversed);
    assert_eq!(
        frame(vec![click(button, PointerButton::Primary, false)], reversed),
        (Some(Action::Custom("Firefox".into())), None)
    );
}

#[test]
fn widget_transmits_action_id_and_never_activates_disabled_or_clipped_control() {
    let context = egui::Context::default();
    let icons = Icons::load(&context);
    let source = ExtensionId::builtin("test.widget");
    let view = |enabled, overflow| {
        WidgetView::new(
            ViewNode::column(
                vec![
                    spacer(Size::Fixed(20.0), Size::Fixed(overflow)),
                    ViewNode::new(Node::Control {
                        kind: ControlKind::Toggle { checked: true },
                        label: "Enabled".into(),
                        action: Action::Custom("switch".into()),
                        enabled,
                        icon: None,
                    })
                    .sized(Size::Fill(1.0), Size::Fixed(22.0)),
                ],
                Flow {
                    gap: Some(0.0),
                    ..Default::default()
                },
            ),
            [100.0, 40.0],
        )
    };
    let origin = pos2(30.0, 30.0);
    let rect = Rect::from_min_size(origin, vec2(100.0, 45.0));
    let result = Cell::new(None);
    let run = |events: Vec<Event>, view: &WidgetView| {
        let _ = context.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    result.set(show_widget(ui, rect, &source, view, &icons, 1.0).map(|a| {
                        assert_eq!(a.source_extension_id, source);
                        a.action
                    }));
                });
            },
        );
        result.take()
    };
    let click = |view: &WidgetView, point| {
        let _ = run(vec![Event::PointerMoved(point)], view);
        let event = |pressed| Event::PointerButton {
            pos: point,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(run(vec![event(true)], view), None);
        run(vec![event(false)], view)
    };
    assert_eq!(
        click(&view(true, 0.0), origin + vec2(15.0, 10.0)),
        Some(Action::Custom("switch".into()))
    );
    assert_eq!(click(&view(false, 0.0), origin + vec2(15.0, 10.0)), None);
    assert_eq!(click(&view(true, 50.0), origin + vec2(15.0, 60.0)), None);
}

#[test]
fn progress_slider_previews_drag_and_dispatches_one_bounded_value_on_release() {
    let ctx = egui::Context::default();
    let icons = Icons::load(&ctx);
    let source = ExtensionId::builtin("test.progress");
    let rect = Rect::from_min_size(pos2(30.0, 30.0), vec2(100.0, 24.0));
    let frame = |events, enabled| {
        let mut action = None;
        let view = WidgetView::new(
            ViewNode::new(Node::Slider {
                fraction: 0.2,
                label: "Progress".into(),
                action: "seek".into(),
                enabled,
            })
            .sized(Size::Fill(1.0), Size::Fixed(24.0)),
            [100.0, 24.0],
        );
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    action = show_widget(ui, rect, &source, &view, &icons, 1.0);
                });
            },
        );
        action
    };
    frame(vec![], true);
    frame(vec![Event::PointerMoved(pos2(50.0, 42.0))], true);
    let button = |x, pressed| Event::PointerButton {
        pos: pos2(x, 42.0),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    assert!(frame(vec![button(50.0, true)], true).is_none());
    assert!(frame(vec![Event::PointerMoved(pos2(110.0, 42.0))], true).is_none());
    let action = frame(vec![button(110.0, false)], true).unwrap();
    assert_eq!(
        action.action,
        Action::SetProgress {
            key: "seek".into(),
            basis_points: 8000
        }
    );
    let key_action = frame(
        vec![Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        true,
    )
    .unwrap();
    assert_eq!(
        key_action.action,
        Action::SetProgress {
            key: "seek".into(),
            basis_points: 2100
        }
    );
    // The focused slider consumes the arrow so the host cannot also turn pages.
    assert!(!ctx.input(|input| input.key_pressed(egui::Key::ArrowRight)));
    frame(vec![], false);
    frame(vec![button(50.0, true)], false);
    assert!(frame(vec![button(50.0, false)], false).is_none());
}
