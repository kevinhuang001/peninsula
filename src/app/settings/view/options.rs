use super::*;

impl SettingsView {
    pub(super) fn capsule_navigation(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut list = child(ui, rect.shrink(5.0), "capsule-navigation");
        egui::ScrollArea::vertical()
            .id_salt("capsule-sections")
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut list, |ui| {
                for section in CapsuleSection::ALL {
                    if menu_row(
                        ui,
                        ("capsule-section", section),
                        section.label(),
                        self.capsule_section == section,
                        None,
                    ) {
                        self.capsule_section = section;
                    }
                }
            });
    }

    pub(super) fn component_navigation(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut list = child(ui, rect.shrink(5.0), "component-navigation");
        egui::ScrollArea::vertical()
            .id_salt("component-sections")
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut list, |ui| {
                for section in ComponentSection::ALL {
                    if menu_row(
                        ui,
                        ("component-section", section),
                        section.label(),
                        self.component_section == section,
                        None,
                    ) {
                        self.component_section = section;
                    }
                }
            });
    }

    pub(super) fn notification_navigation(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        prefs: &AppPreferences,
    ) {
        let owners = notifications::owners(prefs);
        if !owners
            .iter()
            .any(|(id, _)| Some(id) == self.notification_selected.as_ref())
        {
            self.notification_selected = owners.first().map(|(id, _)| id.clone());
        }
        let mut list = child(ui, rect.shrink(5.0), "notification-navigation");
        egui::ScrollArea::vertical()
            .id_salt("notification-owners")
            .auto_shrink([false; 2])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut list, |ui| {
                for (id, title) in owners {
                    if menu_row(
                        ui,
                        ("notification-owner", &id),
                        &title,
                        self.notification_selected.as_ref() == Some(&id),
                        None,
                    ) {
                        self.notification_selected = Some(id);
                    }
                }
            });
    }
}

fn contribution_groups(
    prefs: &AppPreferences,
    kind: ContributionKind,
) -> Vec<(String, Vec<ContributionDescriptor>)> {
    prefs
        .pages
        .iter()
        .filter_map(|page| {
            let entries: Vec<_> = page
                .descriptor
                .contributions
                .iter()
                .filter(|entry| entry.kind == kind)
                .cloned()
                .collect();
            (!entries.is_empty()).then(|| (page.descriptor.name.clone(), entries))
        })
        .collect()
}

pub(super) fn capsule_options(
    ui: &mut egui::Ui,
    prefs: &mut AppPreferences,
    section: CapsuleSection,
) -> bool {
    let mut changed = false;
    match section {
        CapsuleSection::Mascot => {
            changed |= forms::boolean(ui, "显示 Mascot", &mut prefs.mascot_enabled);
            changed |= forms::row(ui, "Mascot 动画", |ui| {
                let before = prefs.mascot_motion.clone();
                let mut value = prefs.mascot_motion.as_str();
                motion_picker(ui, "mascot-motion", &mut value);
                prefs.mascot_motion = value.to_owned();
                prefs.mascot_motion != before
            });
        }
        CapsuleSection::CapsuleStyle => {
            forms::section(ui, "胶囊文字样式");
            changed |= forms::input_row(ui, "字号", |ui| {
                let mut changed = false;
                let selected = CAPSULE_FONT_PRESETS
                    .iter()
                    .min_by(|a, b| {
                        (a.1 - prefs.capsule_text_size)
                            .abs()
                            .total_cmp(&(b.1 - prefs.capsule_text_size).abs())
                    })
                    .map_or("标准", |(label, _)| *label);
                egui::ComboBox::from_id_salt("capsule-font-size")
                    .width(ui.available_width())
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (label, size) in CAPSULE_FONT_PRESETS {
                            changed |= ui
                                .selectable_value(&mut prefs.capsule_text_size, size, label)
                                .changed();
                        }
                    });
                changed
            });
            changed |= forms::input_row(ui, "文字颜色", |ui| {
                let presets = crate::ui::palette::CAPSULE_TEXT_PRESETS;
                let (selected, selected_rgb) = presets
                    .iter()
                    .find(|(_, color)| *color == prefs.capsule_text_color)
                    .map_or(("自定义", prefs.capsule_text_color), |(label, rgb)| {
                        (*label, *rgb)
                    });
                let color = selected_rgb.unwrap_or([255, 255, 255]);
                let mut changed = false;
                egui::ComboBox::from_id_salt("capsule-text-color")
                    .width(ui.available_width())
                    .selected_text(
                        egui::RichText::new(selected)
                            .color(Color32::from_rgb(color[0], color[1], color[2])),
                    )
                    .show_ui(ui, |ui| {
                        for (label, rgb) in presets {
                            let [r, g, b] = rgb.unwrap_or([255, 255, 255]);
                            changed |= ui
                                .selectable_value(
                                    &mut prefs.capsule_text_color,
                                    rgb,
                                    egui::RichText::new(label).color(Color32::from_rgb(r, g, b)),
                                )
                                .changed();
                        }
                    });
                changed
            });
        }

        CapsuleSection::CapsuleSwitch => {
            forms::section(ui, "胶囊开关");
            for (group, entries) in contribution_groups(prefs, ContributionKind::Capsule) {
                forms::section(ui, &group);
                for entry in entries {
                    let mut enabled = prefs.is_enabled(&entry.id);
                    ui.push_id(("capsule-switch", &entry.id), |ui| {
                        if forms::boolean(ui, &entry.title, &mut enabled) {
                            changed |= prefs.set_capsule_item_enabled(&entry.id, enabled);
                        }
                    });
                }
            }
        }
        CapsuleSection::CapsuleOrder => {
            forms::section(ui, "胶囊顺序（仅已开启）");
            let active: Vec<_> = prefs
                .ordered_capsule_items()
                .into_iter()
                .filter(|item| item.enabled)
                .map(|item| item.id.clone())
                .collect();
            if active.is_empty() {
                ui.label("没有已开启的胶囊");
            }
            for id in active {
                let label = contribution_title(prefs, &id);
                let mut direction = 0;
                ui.push_id(("capsule-order", &id), |ui| {
                    forms::row(ui, &label, |ui| {
                        direction = forms::reorder(ui);
                        false
                    });
                });
                if direction != 0 {
                    changed |= prefs.move_capsule_item(&id, direction as isize);
                }
            }
        }
    }
    changed
}

pub(super) fn component_options(
    ui: &mut egui::Ui,
    prefs: &mut AppPreferences,
    section: ComponentSection,
) -> bool {
    let mut changed = false;
    match section {
        ComponentSection::WidgetSwitch => {
            forms::section(ui, "组件开关");
            // Host-owned: present as a fixed, enabled row rather than
            // an explanatory note or a user-controlled contribution.
            ui.add_enabled_ui(false, |ui| {
                let mut enabled = true;
                forms::boolean(ui, "通知中心", &mut enabled);
            });
            for (group, entries) in contribution_groups(prefs, ContributionKind::Widget) {
                forms::section(ui, &group);
                for entry in entries {
                    let mut enabled = prefs.contribution_enabled(&entry);
                    ui.push_id(("widget-switch", &entry.id), |ui| {
                        if forms::boolean(ui, &entry.title, &mut enabled) {
                            prefs.set_contribution_enabled(entry.id.clone(), enabled);
                            changed = true;
                        }
                    });
                }
            }
        }
        ComponentSection::WidgetOrder => {
            forms::section(ui, "组件顺序（仅已开启）");
            forms::row(ui, "通知中心", |ui| {
                ui.label(
                    egui::RichText::new("固定")
                        .text_style(egui::TextStyle::Small)
                        .color(SECONDARY_TEXT),
                );
                false
            });
            let active = prefs.ordered_enabled_widgets();
            if active.is_empty() {
                ui.label("没有已开启的组件");
            }
            for id in active {
                let label = contribution_title(prefs, &id);
                let mut direction = 0;
                ui.push_id(("widget-order", &id), |ui| {
                    forms::row(ui, &label, |ui| {
                        direction = forms::reorder(ui);
                        false
                    });
                });
                if direction != 0 {
                    changed |= prefs.move_widget(&id, direction as isize);
                }
            }
        }
    }
    changed
}

fn contribution_title(prefs: &AppPreferences, id: &ExtensionId) -> String {
    prefs
        .pages
        .iter()
        .flat_map(|page| &page.descriptor.contributions)
        .find(|entry| &entry.id == id)
        .map_or_else(|| id.to_string(), |entry| entry.title.clone())
}

fn motion_picker(ui: &mut egui::Ui, id: &str, value: &mut &str) {
    let label = |mode| match mode {
        "Reduced" => "减少",
        "Off" => "关闭",
        _ => "完整",
    };
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .selected_text(label(*value))
        .show_ui(ui, |ui| {
            for mode in ["Full", "Reduced", "Off"] {
                ui.selectable_value(value, mode, label(mode));
            }
        });
}
