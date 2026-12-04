use super::*;

impl RuntimeExtension for WeatherExtension {
    fn descriptor(&self) -> peninsula_contracts::ExtensionDescriptor {
        let mut d = peninsula_contracts::ExtensionDescriptor::builtin(
            "builtin.weather",
            "天气",
            "天气、预报和预警",
            descriptors(),
        );
        d.settings = WeatherPreferences::schema();
        d.settings_version = 3;
        d.execution_policy = peninsula_contracts::ExecutionPolicy::EventDriven;
        d
    }

    fn setting_search(
        &self,
        provider: &str,
        query: &str,
    ) -> Option<peninsula_extension::SettingSearchTask> {
        if provider != super::super::preferences::CITY_SEARCH_PROVIDER {
            return None;
        }
        let query = query.to_owned();
        Some(Box::new(move |cancellation| {
            peninsula_sdk::http::run_cancellable(&cancellation, client::search_cities(&query))
                .map_err(|error| error.to_string())?
                .ok_or("搜索已取消")?
                .map(|cities| {
                    cities
                        .into_iter()
                        .map(|city| {
                            let detail = city.detail();
                            peninsula_contracts::SearchOption {
                                id: format!("{:.5},{:.5}", city.latitude, city.longitude),
                                label: city.name,
                                detail,
                                data: [
                                    ("latitude".into(), city.latitude.to_string()),
                                    ("longitude".into(), city.longitude.to_string()),
                                ]
                                .into(),
                            }
                        })
                        .collect()
                })
        }))
    }

    fn doctor(&self) -> Vec<peninsula_contracts::DiagnosticCheck> {
        use peninsula_contracts::{DiagnosticCheck as Check, DiagnosticStatus as Status};
        let location = if self.preferences.auto_locate {
            Check::passed("weather-location", "城市位置", "已开启网络位置自动定位。")
        } else if self.preferences.location.is_some() {
            Check::passed("weather-location", "城市位置", "已选择天气城市。")
        } else {
            Check::new(
                "weather-location",
                "城市位置",
                Status::Failed,
                "尚未选择天气城市。",
                Some("在搜索框中输入城市名称，并从结果中选择。"),
            )
        };
        let service = if let Some(error) = &self.error {
            Check::new(
                "weather-service",
                "天气服务",
                Status::Failed,
                error.as_str(),
                Some("检查网络连接，稍后重试；也可以切换到手动城市。"),
            )
        } else if self.snapshot.is_some() {
            Check::passed("weather-service", "天气服务", "最近一次预报请求成功。")
        } else {
            Check::unknown("weather-service", "天气服务", "等待首次天气数据请求。")
        };
        vec![location, service]
    }

    fn on_settings_changed(
        &mut self,
        _: &ExtensionContext,
        _: &ExtensionId,
        values: &peninsula_contracts::Settings,
        _: peninsula_contracts::ReloadPolicy,
    ) -> ExtensionOutput {
        self.set_preferences(&WeatherPreferences::from_settings(values));
        ExtensionOutput {
            invalidated: vec![
                ExtensionId::builtin(WIDGET_ID),
                ExtensionId::builtin(CAPSULE_ID),
            ],
            ..Default::default()
        }
    }
    fn on_start(&mut self, context: &ExtensionContext) -> Result<(), String> {
        let path = context
            .extension_data_dir(&ExtensionId::builtin(ALERTS_ID))
            .join("published.json");
        if let Ok(file) = fs::File::open(&path) {
            self.published_alerts =
                serde_json::from_reader(io::BufReader::new(file)).unwrap_or_default();
        }
        self.alert_history_path = Some(path);
        Ok(())
    }

    fn on_contribution_stop(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == SERVICE_ID {
            self.cancel_fetch();
        }
        Ok(())
    }

    fn on_contribution_state(
        &mut self,
        _: &ExtensionContext,
        active: &std::collections::BTreeMap<ExtensionId, peninsula_contracts::Settings>,
    ) {
        let enabled = active.contains_key(&ExtensionId::builtin(ALERTS_ID));
        if enabled && !self.alerts_enabled {
            self.next_refresh = Instant::now();
        }
        self.alerts_enabled = enabled;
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
        let mut output = ExtensionOutput::default();
        let changed = self.poll_fetch(now, &mut output);
        let started = self.pending.is_none() && now >= self.next_refresh;
        if started {
            self.start_fetch(context);
        }
        if changed {
            output.invalidated = vec![
                ExtensionId::builtin(WIDGET_ID),
                ExtensionId::builtin(CAPSULE_ID),
            ];
        }
        let forecast_hour = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.utc_offset)
            .map(|offset| {
                (time::OffsetDateTime::now_utc().unix_timestamp()
                    + i64::from(offset.whole_seconds()))
                .div_euclid(3600)
            });
        let hour_changed =
            std::mem::replace(&mut self.forecast_hour, forecast_hour) != forecast_hour;
        if (started || hour_changed) && !changed {
            output.invalidated.push(ExtensionId::builtin(WIDGET_ID));
        }
        output
    }

    fn on_action(&mut self, action: Action, now: Instant) -> ExtensionOutput {
        if action != Action::Advance || self.pending.is_some() {
            return ExtensionOutput::default();
        }
        self.next_refresh = now;
        ExtensionOutput {
            invalidated: vec![ExtensionId::builtin(WIDGET_ID)],
            ..ExtensionOutput::default()
        }
    }

    fn widget_view(&self, widget_id: &ExtensionId) -> Option<WidgetView> {
        if widget_id.as_str() != WIDGET_ID {
            return None;
        }
        Some(WidgetView::new(self.root(), WIDGET_SIZE))
    }

    fn capsule_views(&self) -> Vec<CapsuleView> {
        let (icon, label, _color, tooltip) = if let Some(snapshot) = &self.snapshot {
            let mut color = if self.alerts.iter().any(WeatherAlert::is_urgent) {
                ColorSpec::Warning
            } else {
                ColorSpec::Accent
            };
            if self.error.is_some() {
                color = ColorSpec::Danger;
            }
            let today = snapshot.today();
            let tooltip = today.map_or_else(
                || format!("{} {}", snapshot.location.name, snapshot.condition()),
                |today| {
                    format!(
                        "{} {} · 体感 {:.0}° · 最高 {:.0}° / 最低 {:.0}°",
                        snapshot.location.label(),
                        snapshot.condition(),
                        snapshot.current.apparent_temperature,
                        today.high,
                        today.low
                    )
                },
            );
            (
                snapshot.icon(),
                temperature_label(snapshot.current.temperature),
                color,
                tooltip,
            )
        } else if let Some(error) = &self.error {
            (
                "meteo/not-available",
                "--°".to_owned(),
                ColorSpec::Danger,
                error.clone(),
            )
        } else {
            (
                "meteo/partly-cloudy-day",
                "--°".to_owned(),
                ColorSpec::Accent,
                "正在获取天气…".to_owned(),
            )
        };
        vec![CapsuleView {
            id: ExtensionId::builtin(CAPSULE_ID),
            source_extension_id: ExtensionId::builtin(WIDGET_ID),
            content: ViewNode::capsule(
                weather_icon(icon, 25.0),
                crate::capsule_value(label, false),
                CapsuleLayout {
                    leading_size: [25.0, 26.0],
                    gap: 5.0,
                    ..Default::default()
                },
            )
            .color(_color),
            visibility: Default::default(),
            min_width: CAPSULE_WIDTH,
            preferred_width: CAPSULE_WIDTH,
            fit_width: true,
            priority: 0,
            tooltip: Some(tooltip),
        }]
    }
}
