use super::*;

impl RuntimeExtension for RssExtension {
    fn descriptor(&self) -> ExtensionDescriptor {
        let widget = ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "RSS",
            "rss",
            true,
            8,
        )
        .with_size_hint(720.0, 450.0)
        .with_widget_bounds(peninsula_contracts::view::WidgetBounds {
            min: [500.0, 300.0],
            max: [Some(900.0), Some(720.0)],
            resizable: true,
            ..Default::default()
        });
        let notifications = ContributionDescriptor::builtin(
            NOTIFICATION_ID,
            ContributionKind::Notification,
            "RSS 更新提醒",
            "rss",
            true,
            8,
        )
        .with_capabilities(vec![
            peninsula_contracts::Capability::Event,
            peninsula_contracts::Capability::Action,
        ]);
        let service = ContributionDescriptor::builtin(
            SERVICE_ID,
            ContributionKind::BackgroundService,
            "订阅刷新",
            "rss",
            true,
            0,
        )
        .with_execution_policy(peninsula_contracts::ExecutionPolicy::Interval(
            Duration::from_millis(250),
        ));
        let mut descriptor = ExtensionDescriptor::builtin(
            ID,
            "RSS",
            "订阅与阅读 RSS / Atom",
            vec![
                widget.with_dependency(service.id.clone()),
                notifications.with_dependency(service.id.clone()),
                service,
            ],
        );
        descriptor.execution_policy = peninsula_contracts::ExecutionPolicy::EventDriven;
        descriptor.settings = vec![SettingSchema::new(
            "refresh_minutes",
            SettingValue::Integer(10),
            "刷新间隔（分钟）",
        )
        .range(1.0, 180.0)];
        descriptor
    }

    fn on_start(&mut self, ctx: &ExtensionContext) -> Result<(), String> {
        let storage = ctx.sdk().storage().data().clone();
        self.feeds = storage
            .read_json("subscriptions.json")
            .map_err(|error| error.to_string())?
            .unwrap_or_default();
        self.selected = self.feeds.first().map(|feed| feed.url.clone());
        self.storage = Some(storage);
        self.next_refresh = Instant::now();
        Ok(())
    }

    fn on_contribution_start(
        &mut self,
        ctx: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == SERVICE_ID {
            self.fetcher = Some(Fetcher::start(ctx.sdk().tasks())?);
            self.next_refresh = Instant::now();
        }
        Ok(())
    }

    fn on_contribution_stop(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        if id.as_str() == SERVICE_ID {
            self.fetcher = None;
            self.pending.clear();
        }
        if id.as_str() == WIDGET_ID {
            self.reader = None;
        }
        Ok(())
    }

    fn on_contribution_state(
        &mut self,
        _: &ExtensionContext,
        active: &std::collections::BTreeMap<ExtensionId, Settings>,
    ) {
        self.alerts_enabled = active.contains_key(&ExtensionId::builtin(NOTIFICATION_ID));
    }

    fn widget_view(&self, id: &ExtensionId) -> Option<WidgetView> {
        (id.as_str() == WIDGET_ID).then(|| view::build(self))
    }

    fn on_contribution_update(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
        now: Instant,
    ) -> ExtensionOutput {
        if id.as_str() != SERVICE_ID {
            return ExtensionOutput::default();
        }

        let mut changed = false;
        let mut notifications = Vec::new();
        if now >= self.next_refresh {
            for url in self
                .feeds
                .iter()
                .map(|feed| feed.url.clone())
                .collect::<Vec<_>>()
            {
                self.request(url);
            }
            self.next_refresh = now + self.refresh_interval;
            changed = !self.feeds.is_empty();
        }
        let results: Vec<_> = self
            .fetcher
            .as_ref()
            .map(|fetcher| fetcher.results.try_iter().collect())
            .unwrap_or_default();
        for (url, result) in results {
            self.pending.remove(&url);
            let Some(index) = self.feeds.iter().position(|feed| feed.url == url) else {
                continue;
            };
            match result {
                Ok(feed) => match self.receive_feed(index, feed) {
                    Ok(notification) => {
                        self.errors.remove(&url);
                        notifications.extend(notification);
                    }
                    Err(error) => {
                        self.errors.insert(url, error);
                    }
                },
                Err(error) => {
                    self.errors.insert(url, error);
                }
            }
            changed = true;
        }
        if changed {
            let mut output = self.changed();
            output.notifications = notifications;
            output
        } else {
            ExtensionOutput::default()
        }
    }

    fn on_action(&mut self, action: Action, _: Instant) -> ExtensionOutput {
        self.error = None;
        let mut resolved_notifications = Vec::new();
        match action {
            Action::SetText { key, value } if key == "rss-url" => self.draft = value,
            Action::Select(url) if self.feeds.iter().any(|feed| feed.url == url) => {
                self.selected = Some(url)
            }
            Action::Advance => {
                if let Some(url) = &self.selected {
                    self.request(url.clone());
                }
            }
            Action::Custom(key) if key == "add" => self.adding = true,
            Action::Custom(key) if key == "cancel" => self.adding = false,
            Action::Custom(key) if key == "subscribe" => self.error = self.subscribe().err(),
            Action::Custom(key) if key.starts_with("remove-feed:") => {
                let url = &key["remove-feed:".len()..];
                let old = self.feeds.clone();
                self.feeds.retain(|feed| feed.url != url);
                if let Err(error) = self.save() {
                    self.feeds = old;
                    self.error = Some(error);
                } else {
                    self.errors.remove(url);
                    self.pending.remove(url);
                    if self.selected.as_deref() == Some(url) {
                        self.selected = self.feeds.first().map(|feed| feed.url.clone());
                    }
                }
            }
            Action::Custom(key) if key == "unsubscribe" => {
                if let Some(url) = self.selected.clone() {
                    let old = self.feeds.clone();
                    self.feeds.retain(|feed| feed.url != url);
                    if let Err(error) = self.save() {
                        self.feeds = old;
                        self.error = Some(error);
                    } else {
                        self.errors.remove(&url);
                        self.selected = self.feeds.first().map(|feed| feed.url.clone());
                    }
                }
            }
            Action::Custom(key) if key.starts_with("open:") => {
                let target = self
                    .selected
                    .as_ref()
                    .and_then(|url| self.target(url, &key[5..]));
                if let Some(target) = target {
                    self.error = self.open_article(&target).err();
                    if self.error.is_none() {
                        resolved_notifications.push(NotificationKey {
                            source_extension_id: ExtensionId::builtin(NOTIFICATION_ID),
                            notification_id: notification_id(&target.url, &target.article.id),
                        });
                    }
                }
            }
            Action::Custom(key) if key.starts_with("read:") => {
                if let Some(url) = self.selected.clone() {
                    let id = &key[5..];
                    let was_read = self
                        .feeds
                        .iter()
                        .find(|feed| feed.url == url)
                        .is_some_and(|feed| feed.read_ids.contains(id));
                    self.error = self.mark_read(&url, id, !was_read).err();
                    if !was_read && self.error.is_none() {
                        resolved_notifications.push(NotificationKey {
                            source_extension_id: ExtensionId::builtin(NOTIFICATION_ID),
                            notification_id: notification_id(&url, id),
                        });
                    }
                }
            }
            _ => return ExtensionOutput::default(),
        }
        let mut output = self.changed();
        output.resolved_notifications = resolved_notifications;
        output
    }

    fn on_settings_changed(
        &mut self,
        _: &ExtensionContext,
        _: &ExtensionId,
        settings: &Settings,
        _: ReloadPolicy,
    ) -> ExtensionOutput {
        if let Some(SettingValue::Integer(minutes)) = settings.get("refresh_minutes") {
            self.refresh_interval = Duration::from_secs(*minutes as u64 * 60);
            self.next_refresh = Instant::now() + self.refresh_interval;
        }
        self.changed()
    }
}
