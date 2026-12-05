use super::*;

#[test]
fn plugin_names_remain_in_second_column_and_configuration_is_in_the_right_panel() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Extensions,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    let panels = Panels::new(bounds(), true);
    let plugin = text_rect(&output, "番茄钟");
    assert!(panels.plugins.unwrap().contains(plugin.center()));
    click(&ctx, &mut view, &mut prefs, plugin.center());
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(panels
        .form
        .contains(text_rect(&output, "启用扩展").center()));
    assert!(panels
        .form
        .contains(text_rect(&output, "专注分钟数").center()));
    assert!(panels
        .plugins
        .unwrap()
        .contains(text_rect(&output, "系统监控").center()));
    assert!(panels.plugins.unwrap().right() < panels.form.left());
}

#[test]
fn capsule_submenus_keep_configuration_in_the_third_column() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Capsule,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    let panels = Panels::new(bounds(), true);
    assert!(panels
        .plugins
        .unwrap()
        .contains(text_rect(&output, "Mascot").center()));
    assert!(panels
        .form
        .contains(text_rect(&output, "显示 Mascot").center()));
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text == "全局动态效果"
            || text.galley.job.text == "动态效果")));
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "Mascot").center(),
    );
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert_eq!(view.capsule_section, CapsuleSection::Mascot);
    assert!(panels
        .form
        .contains(text_rect(&output, "显示 Mascot").center()));
    toggle_for(&output, "显示 Mascot");
    assert_eq!(view.capsule_section, CapsuleSection::Mascot);
}

#[test]
fn capsule_switches_and_order_live_in_capsule_not_components() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Capsule,
        capsule_section: CapsuleSection::CapsuleSwitch,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    for title in ["Mascot", "胶囊样式", "胶囊开关", "胶囊顺序"] {
        assert!(text_rect(&output, title).width() > 0.0);
    }
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "胶囊顺序").center(),
    );
    assert_eq!(view.capsule_section, CapsuleSection::CapsuleOrder);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "胶囊顺序（仅已开启）").width() > 0.0);

    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "组件").center(),
    );
    assert_eq!(view.section, Section::Components);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    for title in ["组件开关", "组件顺序"] {
        assert!(text_rect(&output, title).width() > 0.0);
    }
    assert!(!output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::Text(text) if text.galley.job.text == "胶囊开关"
            || text.galley.job.text == "胶囊顺序")));
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "组件顺序").center(),
    );
    assert_eq!(view.component_section, ComponentSection::WidgetOrder);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "组件顺序（仅已开启）").width() > 0.0);
    assert!(text_rect(&output, "通知中心").width() > 0.0);
    assert!(text_rect(&output, "固定").width() > 0.0);
}

#[test]
fn notification_owner_navigation_keeps_only_selected_extension_in_form() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Notifications,
        notification_selected: Some(ExtensionId::builtin("builtin.calendar")),
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    let panels = Panels::new(bounds(), true);
    assert!(panels
        .plugins
        .unwrap()
        .contains(text_rect(&output, "日历与时间").center()));
    assert!(panels
        .form
        .contains(text_rect(&output, "节日提醒").center()));
    assert!(notifications::owners(&prefs)
        .iter()
        .all(|(id, _)| prefs.pages.iter().any(|p| p.descriptor.id == *id
            && p.descriptor
                .contributions
                .iter()
                .any(|item| item.kind == ContributionKind::Notification))));
}

#[test]
fn notifications_menu_is_preserved() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Notifications,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "通知").width() > 0.0);
    assert!(text_rect(&output, "关于").width() > 0.0);
}

#[test]
fn component_submenus_only_contain_widget_switch_and_order() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Components,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    for label in ["组件开关", "组件顺序"] {
        assert!(text_rect(&output, label).width() > 0.0, "{label}");
    }
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "组件开关").center(),
    );
    assert_eq!(view.component_section, ComponentSection::WidgetSwitch);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "通知中心").width() > 0.0);
    // Clicking the disabled host-owned switch cannot mutate preferences.
    let fixed_label = text_rect(&output, "通知中心");
    let row_rect = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(r)
                if r.rect.contains(fixed_label.center()) && r.rect.width() > 160.0 =>
            {
                Some(r.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("fixed Notification Center control has a settings row");
    let before = prefs.clone();
    click(
        &ctx,
        &mut view,
        &mut prefs,
        egui::pos2(row_rect.right() - 24.0, row_rect.center().y),
    );
    assert_eq!(prefs, before);
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "组件顺序").center(),
    );
    assert_eq!(view.component_section, ComponentSection::WidgetOrder);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "组件顺序（仅已开启）").width() > 0.0);
}

#[test]
fn capsule_configuration_remains_in_capsule_and_widgets_remain_first_level() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Capsule,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    for title in ["组件", "Mascot", "胶囊样式", "胶囊开关", "胶囊顺序"] {
        assert!(text_rect(&output, title).width() > 0.0);
    }
    click(
        &ctx,
        &mut view,
        &mut prefs,
        text_rect(&output, "组件").center(),
    );
    assert_eq!(view.section, Section::Components);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    let panels = Panels::new(bounds(), true);
    for label in ["组件开关", "组件顺序"] {
        assert!(panels
            .plugins
            .unwrap()
            .contains(text_rect(&output, label).center()));
    }
    assert_eq!(view.component_section, ComponentSection::WidgetSwitch);
    assert!(panels.form.left() > panels.plugins.unwrap().right());
}

#[test]
fn capsule_font_size_is_a_dropdown_and_not_a_numeric_drag_field() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Capsule,
        capsule_section: CapsuleSection::CapsuleStyle,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "字号").width() > 0.0);
    assert!(
        output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text)
                if text.galley.job.text.contains(
                    "标准"
                )
        )),
        "font-size control must render the selected named size"
    );
}

#[test]
fn capsule_text_color_is_a_named_dropdown_with_readable_presets() {
    let ctx = egui::Context::default();
    let mut prefs = AppPreferences::default();
    let mut view = SettingsView {
        section: Section::Capsule,
        capsule_section: CapsuleSection::CapsuleStyle,
        ..Default::default()
    };
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "文字颜色").width() > 0.0);
    assert!(text_rect(&output, "默认").width() > 0.0);

    prefs.capsule_text_color = Some([158, 214, 255]);
    let output = frame(&ctx, &mut view, &mut prefs, vec![]);
    assert!(text_rect(&output, "浅蓝").width() > 0.0);
}
