use super::*;

impl MailExtension {
    pub(super) fn target_data(account_id: &str, uid: u32) -> Option<String> {
        serde_json::to_string(&NotificationTarget {
            account_id: account_id.into(),
            uid,
        })
        .ok()
    }

    pub(super) fn notification(account: &Account, message: &EmailMessage) -> Notification {
        let body = message
            .verification_code
            .as_ref()
            .map(|code| format!("验证码：{code}"))
            .unwrap_or_else(|| message.subject.clone());
        let action = if let Some(code) = &message.verification_code {
            NotificationAction {
                id: "copy-code".into(),
                label: "复制验证码".into(),
                data: Some(code.clone()),
            }
        } else {
            NotificationAction {
                id: "view".into(),
                label: "查看邮件".into(),
                data: Self::target_data(&account.id, message.uid),
            }
        };
        Notification {
            source_id: ExtensionId::builtin(NOTIFICATION_ID),
            id: format!("mail-{}-{}", account.id, message.uid),
            title: format!("{} 的新邮件", message.from),
            body,
            icon: Some("mail".into()),
            priority: NotificationPriority::Normal,
            actions: vec![action],
            created_at: SystemTime::now(),
        }
    }

    pub(super) fn receive(&mut self, result: WorkerResult) -> bool {
        match result {
            WorkerResult::Refreshed { account_id, result } => {
                let Some(account_index) = self
                    .accounts
                    .iter()
                    .position(|account| account.id == account_id)
                else {
                    return false;
                };
                let Some(mailbox) = self.mailboxes.get_mut(&account_id) else {
                    return false;
                };
                mailbox.pending = false;
                match result {
                    Ok(snapshot) => {
                        let account = &mut self.accounts[account_index];
                        account.last_uid = snapshot.next_uid;
                        let mut merged: HashMap<u32, EmailMessage> = mailbox
                            .messages
                            .drain(..)
                            .map(|message| (message.uid, message))
                            .collect();
                        for message in snapshot.messages {
                            merged.insert(message.uid, message);
                        }
                        mailbox.messages = merged.into_values().collect();
                        mailbox.messages.sort_by_key(|message| {
                            (
                                std::cmp::Reverse(message.timestamp),
                                std::cmp::Reverse(message.uid),
                            )
                        });
                        mailbox.messages.truncate(MAX_MESSAGES);
                        mailbox.unread_count = snapshot.unread_count;
                        mailbox.error = None;
                        let notifications = if self.notify_new.load(Ordering::Relaxed) {
                            snapshot
                                .new_messages
                                .iter()
                                .map(|message| Self::notification(account, message))
                                .collect::<Vec<_>>()
                        } else {
                            Vec::new()
                        };
                        self.pending_notifications.extend(notifications);
                        if self.save_accounts().is_err() {
                            self.error = Some("邮件同步游标保存失败".into());
                        }
                    }
                    Err(error) => mailbox.error = Some(error),
                }
                true
            }
            WorkerResult::Opened {
                account_id,
                uid,
                result,
            } => {
                if self
                    .opening
                    .as_ref()
                    .is_some_and(|(id, open_uid)| id == &account_id && *open_uid == uid)
                {
                    self.opening = None;
                }
                match result {
                    Ok(opened) => {
                        if let Some(mailbox) = self.mailboxes.get_mut(&account_id) {
                            if let Some(message) = mailbox
                                .messages
                                .iter_mut()
                                .find(|message| message.uid == uid)
                            {
                                message.is_read = true;
                            }
                            mailbox.unread_count = opened.unread_count;
                            mailbox.error = None;
                        }
                        match self.show_message(opened) {
                            Ok(()) => self.error = None,
                            Err(error) => self.error = Some(error),
                        }
                    }
                    Err(error) => {
                        if let Some(mailbox) = self.mailboxes.get_mut(&account_id) {
                            mailbox.error = Some(error.clone());
                        }
                        self.error = Some(error);
                    }
                }
                true
            }
        }
    }

    pub(super) fn show_message(&mut self, message: OpenedMessage) -> Result<(), String> {
        if self.reader.as_ref().is_none_or(reader::Reader::is_closed) {
            self.reader = None;
            self.reader = Some(reader::Reader::new(reader::ReaderFile::Email)?);
        }
        let body = ammonia::Builder::default()
            .rm_tags(&["img", "iframe", "video", "audio", "form", "input", "style"])
            .clean(&message.body)
            .to_string();
        let html = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>body{{font:16px/1.65 system-ui,-apple-system,sans-serif;color:#202124;background:#fff;margin:0;padding:36px;max-width:900px}}header{{border-bottom:1px solid #ddd;padding-bottom:18px;margin-bottom:26px}}h1{{font-size:24px;line-height:1.3;margin:0 0 14px}}.meta{{color:#687078;font-size:14px}}pre{{white-space:pre-wrap;word-break:break-word}}</style></head><body><header><h1>{}</h1><div class=\"meta\">发件人：{}<br>{}</div></header><main>{}</main></body></html>",
            escape_html(&message.subject),
            escape_html(&message.subject),
            escape_html(&message.from),
            escape_html(&message.date),
            body
        );
        self.reader
            .as_ref()
            .expect("reader initialized")
            .show_html(&message.subject, &html, None)
    }
}

impl NotificationPresentationProvider for MailExtension {
    fn handles_notification(&self, source_id: &ExtensionId) -> bool {
        source_id.as_str() == NOTIFICATION_ID
    }

    fn on_notification_action(
        &mut self,
        notification: &Notification,
        action: &NotificationAction,
    ) -> Result<(), String> {
        if !self.handles_notification(&notification.source_id) {
            return Err("未知的邮件通知操作".into());
        }
        if action.id == "copy-code" {
            let code = action
                .data
                .as_deref()
                .filter(|code| !code.is_empty())
                .ok_or("通知中没有验证码")?;
            let mut clipboard = arboard::Clipboard::new()
                .map_err(|error| format!("无法访问系统剪贴板：{error}"))?;
            return clipboard
                .set_text(code.to_owned())
                .map_err(|error| format!("复制验证码失败：{error}"));
        }
        if action.id != "view" {
            return Err("未知的邮件通知操作".into());
        }
        let target: NotificationTarget =
            serde_json::from_str(action.data.as_deref().ok_or("通知中没有邮件信息")?)
                .map_err(|error| error.to_string())?;
        self.queue_open(&target.account_id, target.uid)
    }
}
