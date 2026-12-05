use super::*;

#[test]
fn secret_editor_buttons_respond_to_clicks() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Secrets,
        secret_dialog_open: true,
        secret_key: "example".into(),
        secret_value: "token".into(),
        ..Default::default()
    };
    frame(&ctx, &mut view, &mut prefs, vec![]);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "保存 Secret").center(),
    );
    assert_eq!(view.secret_status, "秘密存储不可用");
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "取消").center(),
    );
    assert!(!view.secret_dialog_open);
}

#[test]
fn stopped_extension_forms_are_editable_and_switching_plugins_keeps_values() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let id = ExtensionId::builtin("builtin.calendar");
    // The merged calendar is enabled by default because its month Widget is
    // enabled; explicitly stop it to test offline settings editing.
    prefs
        .pages
        .iter_mut()
        .find(|page| page.descriptor.id == id)
        .expect("calendar settings page")
        .enabled = false;
    let mut view = SettingsView {
        section: Section::Extensions,
        selected: Some(id.clone()),
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    let switch = toggle_for(&output, "中国地区显示农历");
    click(&ctx, &mut view, &mut prefs, switch.center());
    let page = prefs.pages.iter().find(|p| p.descriptor.id == id).unwrap();
    assert!(!page.enabled);
    assert_eq!(page.values["show_lunar"], SettingValue::Boolean(false));
    assert_eq!(
        prefs.edits,
        [crate::surfaces::settings::SettingsEdit::ExtensionValues(
            id.clone()
        )]
        .into()
    );
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    click(
        &ctx,
        &mut view,
        &mut prefs,
        toggle_for(&output, "启用扩展").center(),
    );
    assert!(
        prefs
            .pages
            .iter()
            .find(|p| p.descriptor.id == id)
            .unwrap()
            .enabled
    );
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "番茄钟").center(),
    );
    // The merged calendar moved earlier in the list; restoration is tested
    // independently of how far the navigational column was scrolled.
    view.selected = Some(id.clone());
    frame(&ctx, &mut view, &mut prefs, vec![]);
    assert_eq!(view.selected.as_ref(), Some(&id));
    assert_eq!(
        prefs
            .pages
            .iter()
            .find(|p| p.descriptor.id == id)
            .unwrap()
            .values["show_lunar"],
        SettingValue::Boolean(false)
    );
}

#[test]
fn market_notification_settings_show_one_shared_interval_and_asset_rules() {
    use peninsula_contracts::{ContributionDescriptor, SettingSchema};
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let id = ExtensionId::builtin("builtin.market/assets/stock/AAPL/price-alert");
    let market = prefs
        .pages
        .iter_mut()
        .find(|page| page.descriptor.id.as_str() == "builtin.market")
        .expect("market extension is registered");
    market.descriptor.contributions.push(
        ContributionDescriptor::builtin(
            "builtin.market/assets/stock/AAPL/price-alert",
            ContributionKind::Notification,
            "AAPL 价格提醒",
            "bell",
            false,
            100,
        )
        .with_group(vec!["股票".into()])
        .with_setup(true)
        .with_settings(
            1,
            vec![
                SettingSchema {
                    options: vec!["高于".into(), "低于".into()],
                    ..SettingSchema::new("condition", SettingValue::Enum("高于".into()), "触发条件")
                },
                SettingSchema::new("threshold", SettingValue::Float(0.0), "目标价格")
                    .range(0.0, 1_000_000.0)
                    .number_text("例如 150.50")
                    .activation_positive(),
            ],
        ),
    );
    // An alert may be enabled before its activation threshold is complete.
    prefs.set_contribution_enabled(id.clone(), true);
    assert!(!prefs.contribution_values.contains_key(&id));
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 1400.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let owner = ExtensionId::builtin("builtin.market");
                notifications::options(ui, &mut prefs, Some(&owner), &mut HashMap::new());
            });
        },
    );
    for label in [
        "统一最短提醒间隔",
        "股票",
        "AAPL 价格提醒",
        "启用提醒",
        "触发条件",
        "目标价格",
    ] {
        assert!(text_rect(&output, label).width() > 0.0, "{label}");
    }
    let group = text_rect(&output, "股票");
    let item = text_rect(&output, "AAPL 价格提醒");
    assert!(item.top() > group.bottom());
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text == "市场")));
    // The asset settings are grouped inside their own bordered card;
    // absolute text indents depend on font metrics and are not the hierarchy.
    assert!(output.shapes.iter().any(|shape| match &shape.shape {
        egui::Shape::Rect(rect) => {
            rect.stroke.color == BORDER
                && rect.rect.contains(item.center())
                && rect.rect.top() > group.bottom()
                && rect.rect.height() > 55.0
        }
        _ => false,
    }));
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text.contains(
            "所有市场价格通知共用上述间隔"
        )
    )));
    assert_eq!(
        prefs.contribution_values[&id]["condition"],
        SettingValue::Enum("高于".into())
    );
    assert_eq!(
        prefs.contribution_values[&id]["threshold"],
        SettingValue::Float(0.0)
    );
    assert!(text_rect(&output, "目标价格：需填写大于 0 的数值").width() > 0.0);
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text.contains(
            "待配置：请完成必填配置后启用提醒"
        )
    )));
    prefs
        .contribution_values
        .get_mut(&id)
        .unwrap()
        .insert("threshold".into(), SettingValue::Float(150.50));
    let configured = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 1400.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let owner = ExtensionId::builtin("builtin.market");
                notifications::options(ui, &mut prefs, Some(&owner), &mut HashMap::new());
            });
        },
    );
    assert!(!configured.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text.contains(
            "需填写大于 0 的数值"
        )
    )));
    assert!(prefs.contribution_enabled(
        &prefs
            .pages
            .iter()
            .flat_map(|p| &p.descriptor.contributions)
            .find(|entry| entry.id == id)
            .unwrap()
            .clone()
    ));
}

#[test]
fn generic_number_text_accepts_decimals_and_rejects_invalid_values() {
    use peninsula_contracts::SettingSchema;
    let schema = SettingSchema::new("value", SettingValue::Float(0.0), "数值")
        .range(0.0, 1_000_000.0)
        .number_text("例如 150.50");
    for (input, value) in [
        ("  150.25  ", 150.25),
        ("0.001", 0.001),
        ("", 0.0),
        ("0", 0.0),
    ] {
        assert_eq!(
            forms::parse_number_text(&schema, input),
            Some(SettingValue::Float(value))
        );
    }
    for invalid in ["-5", "NaN", "inf", "abc", "10.3.2"] {
        assert_eq!(forms::parse_number_text(&schema, invalid), None);
    }
}

#[test]
fn contribution_save_errors_are_visible_in_the_settings_panel() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Notifications,
        ..Default::default()
    };
    view.set_save_error(Some("文件系统拒绝写入".into()));
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "设置未保存：文件系统拒绝写入").width() > 0.0);
}

#[test]
fn notification_price_edit_is_reported_as_dirty_to_the_app_save_pipeline() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let alert = ExtensionId::builtin("builtin.market/assets/stock/AAPL/price-alert");
    let owner = ExtensionId::builtin("builtin.market");
    let mut view = SettingsView {
        section: Section::Notifications,
        notification_selected: Some(owner),
        ..Default::default()
    };
    // AppPreferences::default() has only the static registry; at runtime the
    // Market owner registers AAPL through its dynamic contribution snapshot.
    let (_, dynamic) = peninsula_builtins::runtimes()
        .into_iter()
        .find(|runtime| runtime.descriptor().id.as_str() == "builtin.market")
        .expect("market runtime")
        .dynamic_contributions(None)
        .expect("market dynamic registrations");
    prefs
        .pages
        .iter_mut()
        .find(|page| page.descriptor.id.as_str() == "builtin.market")
        .expect("market settings page")
        .descriptor
        .contributions
        .extend(dynamic);
    view.number_drafts
        .insert((alert.clone(), "threshold".into()), "120".into());
    let mut dirty = false;
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 1000.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                // Keep the AAPL field in the visible viewport; egui virtualizes
                // rows beyond its scroll area, so a short viewport cannot edit it.
                let full = Rect::from_min_size(Pos2::ZERO, egui::vec2(SettingsView::WIDTH, 940.0));
                dirty = view.show(ui, full, &mut prefs);
            });
        },
    );
    assert!(dirty, "valid number edits must reach the app save pipeline");
    assert_eq!(
        prefs.contribution_values[&alert]["threshold"],
        SettingValue::Float(120.0)
    );
}

#[test]
fn number_text_drafts_keep_stored_values_in_sync_with_visible_valid_prices() {
    let ctx = egui::Context::default();
    let owner = ExtensionId::builtin("builtin.market/assets/stock/AAPL/price-alert");
    let field =
        peninsula_contracts::SettingSchema::new("threshold", SettingValue::Float(0.0), "目标价格")
            .range(0.0, 1_000_000.0)
            .number_text("例如 150.50")
            .activation_positive();
    let mut value = SettingValue::Float(0.0);
    let mut drafts = HashMap::new();
    drafts.insert((owner.clone(), field.key.clone()), "120".into());
    let mut changed = false;
    let _ = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            changed =
                forms::setting_control_with_draft(ui, &field, &mut value, &owner, &mut drafts);
        });
    });
    assert!(changed);
    assert_eq!(value, SettingValue::Float(120.0));
    assert!(field.activation_ready(&value));
}

#[test]
fn notification_page_has_a_bounded_content_width() {
    let ctx = egui::Context::default();
    let prefs = AppPreferences::default();
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0))),
            ..Default::default()
        },
        |ctx| {
            let view = SettingsView {
                section: Section::Notifications,
                ..Default::default()
            };
            assert!(view.width(ctx, &prefs) < 700.0);
            assert!(view.width(ctx, &prefs) > 550.0);
        },
    );
}

#[test]
fn notification_renderer_is_generic_for_calendar_contributions() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let output = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 1400.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let owner = ExtensionId::builtin("builtin.calendar");
                notifications::options(ui, &mut prefs, Some(&owner), &mut HashMap::new());
            });
        },
    );
    for label in ["节日提醒", "提醒时间", "小时（24 小时制）"] {
        assert!(text_rect(&output, label).width() > 0.0, "{label}");
    }
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text == "日历与时间")));
}
