use super::*;

impl RuntimeExtension for MailExtension {
    fn descriptor(&self) -> ExtensionDescriptor {
        let widget = ContributionDescriptor::builtin(
            WIDGET_ID,
            ContributionKind::Widget,
            "邮件",
            "mail",
            true,
            9,
        )
        .with_size_hint(720.0, 450.0)
        .with_widget_bounds(WidgetBounds {
            min: [500.0, 300.0],
            max: [Some(900.0), Some(720.0)],
            resizable: true,
            ..Default::default()
        });
        let notifications = ContributionDescriptor::builtin(
            NOTIFICATION_ID,
            ContributionKind::Notification,
            "新邮件提醒",
            "mail",
            true,
            9,
        )
        .with_capabilities(vec![
            peninsula_contracts::Capability::Event,
            peninsula_contracts::Capability::Action,
        ]);
        let mut descriptor = ExtensionDescriptor::builtin(
            ID,
            "邮件",
            "IMAP 邮箱分账号阅读、已读同步与新邮件提醒",
            vec![
                widget
                    .with_dependency(ExtensionId::builtin(SERVICE_ID))
                    .with_execution_policy(peninsula_contracts::ExecutionPolicy::Interval(
                        Duration::from_millis(250),
                    )),
                notifications.with_dependency(ExtensionId::builtin(SERVICE_ID)),
                ContributionDescriptor::builtin(
                    SERVICE_ID,
                    ContributionKind::BackgroundService,
                    "IMAP 同步",
                    "mail",
                    true,
                    0,
                )
                .with_execution_policy(
                    peninsula_contracts::ExecutionPolicy::Interval(Duration::from_millis(250)),
                ),
            ],
        );
        descriptor.execution_policy = peninsula_contracts::ExecutionPolicy::EventDriven;
        descriptor.settings_version = 2;
        descriptor.settings = vec![SettingSchema::new(
            REFRESH_MINUTES_KEY,
            SettingValue::Integer(DEFAULT_REFRESH_MINUTES),
            "邮件刷新间隔（分钟）",
        )
        .range(1.0, 60.0)];
        descriptor
    }

    fn on_start(&mut self, ctx: &ExtensionContext) -> Result<(), String> {
        let storage = ctx.sdk().storage();
        let secrets = ctx.sdk().secrets();
        self.load_accounts(storage, secrets)?;
        self.next_refresh = Instant::now();
        Ok(())
    }

    fn on_contribution_start(
        &mut self,
        ctx: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        match id.as_str() {
            SERVICE_ID => {
                self.worker = Some(Worker::start(ctx.sdk().tasks(), self.notify_new.clone())?);
                self.next_refresh = Instant::now();
            }
            WIDGET_ID => {
                self.widget_worker =
                    Some(Worker::start(ctx.sdk().tasks(), self.notify_new.clone())?)
            }
            _ => {}
        }
        Ok(())
    }

    fn on_contribution_stop(
        &mut self,
        _: &ExtensionContext,
        id: &ExtensionId,
    ) -> Result<(), String> {
        match id.as_str() {
            SERVICE_ID => {
                self.worker = None;
                for mailbox in self.mailboxes.values_mut() {
                    mailbox.pending = false;
                }
            }
            WIDGET_ID => {
                self.widget_worker = None;
                self.reader = None;
                self.opening = None;
            }
            NOTIFICATION_ID => self.pending_notifications.clear(),
            _ => {}
        }
        Ok(())
    }

    fn on_contribution_state(
        &mut self,
        _: &ExtensionContext,
        active: &std::collections::BTreeMap<ExtensionId, Settings>,
    ) {
        self.notify_new.store(
            active.contains_key(&ExtensionId::builtin(NOTIFICATION_ID)),
            Ordering::Relaxed,
        );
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
        let mut changed = self.poll_worker();
        if id.as_str() == SERVICE_ID && now >= self.next_refresh {
            self.refresh_accounts();
            self.next_refresh = now + self.refresh_interval;
            changed |= !self.accounts.is_empty();
        }
        if changed {
            let mut output = self.invalidated();
            output.notifications = std::mem::take(&mut self.pending_notifications);
            output
        } else {
            ExtensionOutput::default()
        }
    }

    fn on_action(&mut self, action: Action, now: Instant) -> ExtensionOutput {
        self.error = None;
        match action {
            Action::SetText { key, value } => match key.as_str() {
                "mail-email" => self.email_draft = value,
                "mail-server" => self.server_draft = value,
                "mail-port" => self.port_draft = value,
                "mail-password" => self.password_draft = value,
                _ => return ExtensionOutput::default(),
            },
            Action::Select(id) if self.accounts.iter().any(|account| account.id == id) => {
                self.selected = Some(id.clone());
                if let Some(account) = self
                    .accounts
                    .iter()
                    .find(|account| account.id == id)
                    .cloned()
                {
                    self.request_refresh(&account);
                }
            }
            Action::Select(provider) if provider.starts_with("provider:") => {
                match &provider[9..] {
                    "gmail" => self.set_provider("imap.gmail.com"),
                    "outlook" => self.set_provider("outlook.office365.com"),
                    "yahoo" => self.set_provider("imap.mail.yahoo.com"),
                    "icloud" => self.set_provider("imap.mail.me.com"),
                    "qq" => self.set_provider("imap.qq.com"),
                    "163" => self.set_provider("imap.163.com"),
                    "126" => self.set_provider("imap.126.com"),
                    "custom" => {
                        self.server_draft.clear();
                        self.port_draft = "993".into();
                    }
                    _ => {}
                }
                self.adding = true;
            }
            Action::Advance => {
                self.refresh_selected();
                self.next_refresh = now + self.refresh_interval;
            }
            Action::Custom(key) if key == "add" => self.adding = true,
            Action::Custom(key) if key == "cancel" => {
                self.adding = false;
                self.password_draft.clear();
            }
            Action::Custom(key) if key == "save-account" => {
                self.error = self.add_account().err();
            }
            Action::Custom(key) if key.starts_with("remove-account:") => {
                self.error = self.remove_account(&key["remove-account:".len()..]).err();
            }
            Action::Custom(key) if key.starts_with("open:") => {
                match serde_json::from_str::<NotificationTarget>(&key[5..]) {
                    Ok(target) => {
                        self.error = self.queue_open(&target.account_id, target.uid).err()
                    }
                    Err(error) => self.error = Some(format!("邮件信息无效：{error}")),
                }
            }
            _ => return ExtensionOutput::default(),
        }
        self.invalidated()
    }

    fn on_settings_changed(
        &mut self,
        _: &ExtensionContext,
        _: &ExtensionId,
        settings: &Settings,
        _: ReloadPolicy,
    ) -> ExtensionOutput {
        self.configure(settings);
        self.invalidated()
    }
}
