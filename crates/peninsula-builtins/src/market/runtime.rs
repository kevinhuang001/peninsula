use super::*;

impl RuntimeExtension for MarketExtension {
    fn descriptor(&self) -> ExtensionDescriptor {
        let widget = ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "市场行情",
            "chart",
            true,
            6,
        )
        .with_size_hint(560.0, 430.0)
        .with_widget_bounds(WidgetBounds {
            min: [430.0, 290.0],
            max: [Some(780.0), Some(690.0)],
            resizable: true,
            fit_height: true,
            overflow: Overflow::Scroll(ScrollAxes::Vertical),
            ..Default::default()
        });
        let service_id = ExtensionId::builtin(SERVICE_ID);
        let service = ContributionDescriptor::builtin(
            SERVICE_ID,
            ContributionKind::BackgroundService,
            "行情服务",
            "chart",
            true,
            0,
        )
        .with_execution_policy(ExecutionPolicy::Interval(Duration::from_millis(250)));
        let mut descriptor = ExtensionDescriptor::builtin(
            ID,
            "市场",
            "股票与加密资产行情自选表格",
            vec![widget.with_dependency(service_id), service],
        );
        descriptor.execution_policy = ExecutionPolicy::EventDriven;
        descriptor.settings = vec![SettingSchema::new(
            SETTINGS_ALERT_INTERVAL,
            SettingValue::Integer(i64::from(DEFAULT_ALERT_INTERVAL_MINUTES)),
            "统一最短提醒间隔",
        )
        .range(1.0, 10_080.0)
        .with_unit("分钟")
        .in_notifications()];
        descriptor
    }

    fn on_settings_changed(
        &mut self,
        _: &ExtensionContext,
        _: &ExtensionId,
        values: &Settings,
        _: ReloadPolicy,
    ) -> ExtensionOutput {
        if let Some(SettingValue::Integer(minutes)) = values.get(SETTINGS_ALERT_INTERVAL) {
            self.alert_interval_minutes = (*minutes).clamp(1, 10_080) as u32;
        }
        ExtensionOutput::default()
    }

    fn on_contribution_state(
        &mut self,
        _: &ExtensionContext,
        active: &BTreeMap<ExtensionId, Settings>,
    ) {
        if self.active.keys().ne(active.keys()) {
            self.refresh_requested = true;
        }
        self.active.clone_from(active);
    }

    fn on_contribution_stop(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == SERVICE_ID {
            self.pending = None;
            self.pending_notifications.clear();
            self.refreshing = false;
        }
        Ok(())
    }

    fn on_start(&mut self, context: &ExtensionContext) -> Result<(), String> {
        let path = context
            .extension_data_dir(&ExtensionId::builtin(ID))
            .join("watchlist.json");
        if let Ok(file) = fs::File::open(&path) {
            if let Ok(watchlist) = serde_json::from_reader::<_, Watchlist>(file) {
                self.watchlist = watchlist;
                self.watchlist.assets =
                    normalize_assets(std::mem::take(&mut self.watchlist.assets));
            }
        }
        self.watchlist_path = Some(path);
        self.quotes = loading_quotes(&self.watchlist.assets);
        self.next_refresh = Instant::now();
        Ok(())
    }

    fn on_stop(&mut self, _: &ExtensionContext) -> Result<(), String> {
        self.pending = None;
        self.refreshing = false;
        Ok(())
    }

    fn on_contribution_update(
        &mut self,
        context: &ExtensionContext,
        id: &ExtensionId,
        now: Instant,
    ) -> ExtensionOutput {
        if id.as_str() != SERVICE_ID {
            return ExtensionOutput::default();
        }
        let mut changed = self.poll_fetch(now);
        if self.pending.is_none() && (self.refresh_requested || now >= self.next_refresh) {
            self.start_fetch(context);
            changed = true;
        }
        ExtensionOutput {
            invalidated: changed
                .then(|| ExtensionId::builtin(WIDGET_ID))
                .into_iter()
                .collect(),
            notifications: std::mem::take(&mut self.pending_notifications),
            ..Default::default()
        }
    }

    fn widget_view(&self, widget_id: &ExtensionId) -> Option<peninsula_contracts::WidgetView> {
        (widget_id.as_str() == WIDGET_ID).then(|| view::build(self))
    }

    fn capsule_refresh_interval(&self) -> Option<Duration> {
        Some(REFRESH_INTERVAL)
    }

    fn capsule_views(&self) -> Vec<CapsuleView> {
        view::capsule(self)
    }

    fn dynamic_contributions(
        &self,
        accepted: Option<u64>,
    ) -> Option<(u64, Vec<ContributionDescriptor>)> {
        if accepted == Some(self.watchlist_revision) {
            return None;
        }
        let service = ExtensionId::builtin(SERVICE_ID);
        Some((
            self.watchlist_revision,
            self.watchlist
                .assets
                .iter()
                .flat_map(|asset| {
                    let capsule = ContributionDescriptor::new(
                        capsule_item_id(asset),
                        ContributionKind::Capsule,
                        asset.symbol.clone(),
                        "chart",
                        false,
                        100,
                    )
                    .with_dependency(service.clone());
                    let notification = ContributionDescriptor::new(
                        alert_id(asset),
                        ContributionKind::Notification,
                        format!("{} 价格提醒", asset.symbol),
                        "bell",
                        false,
                        100,
                    )
                    .with_dependency(service.clone())
                    .with_group(vec![match asset.kind {
                        MarketKind::Stock => "股票".into(),
                        MarketKind::Crypto => "加密货币".into(),
                    }])
                    .with_setup(true)
                    .with_settings(
                        1,
                        vec![
                            SettingSchema {
                                options: vec!["高于".into(), "低于".into()],
                                ..SettingSchema::new(
                                    CONDITION,
                                    SettingValue::Enum("高于".into()),
                                    "触发条件",
                                )
                            },
                            SettingSchema {
                                constraints: peninsula_contracts::Constraints {
                                    min: Some(0.0),
                                    ..Default::default()
                                },
                                ..SettingSchema::new(
                                    THRESHOLD,
                                    SettingValue::Float(0.0),
                                    "目标价格",
                                )
                                .number_text("例如 150.50")
                                .activation_positive()
                            },
                        ],
                    );
                    [capsule, notification]
                })
                .collect(),
        ))
    }

    fn on_action(&mut self, action: Action, _now: Instant) -> ExtensionOutput {
        match action {
            Action::SetText { key, value } if key == ADD_KEY => {
                self.draft = value;
                self.error = None;
            }
            Action::Advance => {
                self.refresh_requested = true;
                self.error = None;
            }
            Action::Custom(value) if value == ADD_ACTION => {
                self.add_asset();
                if self.error.is_none() {
                    self.add_open = false;
                }
            }
            Action::Custom(value) if value == ADD_OPEN_ACTION => {
                self.error = None;
                self.add_open = true;
            }
            Action::Custom(value) if value == ADD_CANCEL_ACTION => {
                self.error = None;
                self.add_open = false;
            }
            Action::Custom(value) if value.starts_with(REMOVE_PREFIX) => {
                let tail = &value[REMOVE_PREFIX.len()..];
                if let Some((kind, symbol)) = tail.split_once(':') {
                    let kind = match kind {
                        "stock" => Some(MarketKind::Stock),
                        "crypto" => Some(MarketKind::Crypto),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        self.remove_asset(kind, symbol);
                    }
                }
            }
            _ => return ExtensionOutput::default(),
        }
        ExtensionOutput {
            invalidated: vec![ExtensionId::builtin(WIDGET_ID)],
            ..Default::default()
        }
    }
}
