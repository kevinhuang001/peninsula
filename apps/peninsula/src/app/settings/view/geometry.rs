use super::*;

impl SettingsView {
    pub fn width(&self, context: &egui::Context, prefs: &AppPreferences) -> f32 {
        let extra_column = matches!(
            self.section,
            Section::Extensions | Section::Capsule | Section::Components | Section::Notifications
        );
        let chrome = 24.0
            + SIDEBAR_WIDTH
            + COLUMN_GAP
            + 2.0 * PANEL_INSET
            + if extra_column {
                PLUGIN_WIDTH + COLUMN_GAP
            } else {
                0.0
            };
        // The native viewport is *already* limited to 75% of the monitor in
        // App::update_viewport_size. Applying 75% again compressed three-column
        // forms to 56% of the monitor on smaller displays.
        let limit = (context.screen_rect().width() * 0.96).max(1.0);
        let available = (limit - chrome).max(1.0);
        let content_width = if matches!(
            self.section,
            Section::Extensions | Section::Capsule | Section::Components
        ) {
            EXTENSION_FORM_WIDTH
        } else if self.section == Section::Notifications {
            NOTIFICATION_FORM_WIDTH
        } else if self.section == Section::Secrets {
            360.0
        } else if self.section == Section::QuietHours {
            quiet_view::preferred_width(context, &prefs.quiet_hours).max(
                if self.quiet_dialog.is_some() {
                    300.0
                } else {
                    0.0
                },
            )
        } else {
            let mut measure = egui::Ui::new(
                context.clone(),
                egui::Id::new("settings-width-measure"),
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(available, 10_000.0),
                    ))
                    .sizing_pass()
                    .invisible(),
            );
            configure(&mut measure);
            let mut preview = Self {
                section: self.section,
                selected: self
                    .selected
                    .clone()
                    .or_else(|| prefs.pages.first().map(|p| p.descriptor.id.clone())),
                capsule_section: self.capsule_section,
                component_section: self.component_section,
                searches: self.searches.clone(),
                secret_keys: self.secret_keys.clone(),
                secret_store: self.secret_store.clone(),
                encryption_dialog: self.encryption_dialog,
                startup: self.startup.clone(),
                ..Default::default()
            };
            preview.content(&mut measure, &mut prefs.clone());
            measure.min_rect().width()
        };
        // Leave room for the shared title bar; larger forms follow their content.
        (chrome + content_width).ceil().max(380.0).min(limit)
    }

    pub fn extra_height(&self, context: &egui::Context, prefs: &AppPreferences) -> f32 {
        let width = self.width(context, prefs);
        let panels = Panels::new(
            Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 10_000.0)),
            matches!(
                self.section,
                Section::Extensions
                    | Section::Capsule
                    | Section::Components
                    | Section::Notifications
            ),
        );
        let mut measure = egui::Ui::new(
            context.clone(),
            egui::Id::new("settings-content-measure"),
            egui::UiBuilder::new()
                .max_rect(panels.form.shrink(PANEL_INSET))
                .sizing_pass()
                .invisible(),
        );
        configure(&mut measure);
        let mut preview = Self {
            section: self.section,
            selected: self
                .selected
                .clone()
                .or_else(|| prefs.pages.first().map(|p| p.descriptor.id.clone())),
            capsule_section: self.capsule_section,
            component_section: self.component_section,
            notification_selected: self.notification_selected.clone().or_else(|| {
                notifications::owners(prefs)
                    .first()
                    .map(|(id, _)| id.clone())
            }),
            quiet_dialog: None,
            searches: self.searches.clone(),
            secret_keys: self.secret_keys.clone(),
            secret_store: self.secret_store.clone(),
            encryption_dialog: self.encryption_dialog,
            startup: self.startup.clone(),
            ..Default::default()
        };
        let content_height = if self.section == Section::QuietHours {
            106.0 + 28.0 * prefs.quiet_hours.periods().len().max(1) as f32
        } else {
            preview.content(&mut measure, &mut prefs.clone());
            measure.min_rect().height().max(
                if self.section == Section::Secrets && self.secret_dialog_open {
                    320.0
                } else {
                    0.0
                },
            )
        };
        // Menu row height follows the global typography preset, so larger
        // text never overlaps the next entry. Wheel scrolling remains the
        // fallback whenever the monitor is shorter than the natural content.
        let navigation_height =
            Section::ALL.len() as f32 * (navigation_row_height(context) + 8.0) + 10.0;
        let content_height = if self.section == Section::Extensions {
            content_height.max(EXTENSION_FORM_HEIGHT)
        } else {
            content_height
        };
        content_height.max(navigation_height) + 41.0 + 8.0 + 2.0 * PANEL_INSET
    }
}
