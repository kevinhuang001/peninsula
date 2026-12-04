use super::*;

impl MailExtension {
    pub(super) fn save_accounts(&self) -> Result<(), String> {
        let storage = self
            .storage
            .as_ref()
            .ok_or_else(|| "邮件设置目录尚未就绪".to_owned())?;
        storage
            .config()
            .write_json(ACCOUNT_FILE, &self.accounts)
            .map_err(|error| error.to_string())
    }

    pub(super) fn add_account(&mut self) -> Result<(), String> {
        let email = self.email_draft.trim().to_owned();
        if !email.contains('@') || email.chars().any(char::is_whitespace) {
            return Err("请输入有效的邮箱地址".into());
        }
        let server = self.server_draft.trim().to_ascii_lowercase();
        if server.is_empty()
            || server.contains('/')
            || server.contains('@')
            || server.chars().any(char::is_whitespace)
        {
            return Err("请输入有效的 IMAP 服务器地址".into());
        }
        let port = self
            .port_draft
            .trim()
            .parse::<u16>()
            .map_err(|_| "端口需要是 1–65535 之间的数字".to_owned())?;
        let password = self.password_draft.trim().to_owned();
        if password.is_empty() {
            return Err("请输入邮箱密码或应用专用密码".into());
        }
        let id = format!("{}|{}:{}", email.to_ascii_lowercase(), server, port);
        let previous = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .cloned();
        let secrets = self
            .secrets
            .as_ref()
            .ok_or_else(|| "邮件密钥存储尚未就绪".to_owned())?
            .clone();
        let previous_password = if previous.is_some() {
            secrets
                .get(&id)
                .map_err(|error| format!("无法读取原邮箱密码：{error}"))?
        } else {
            None
        };
        let account = Account {
            id: id.clone(),
            email: email.clone(),
            server,
            port,
            last_uid: previous.as_ref().and_then(|account| account.last_uid),
        };

        let backend = secrets
            .set(&id, &password)
            .map_err(|error| format!("无法保存邮箱密码：{error}"))?;
        if let Some(existing) = self.accounts.iter_mut().find(|existing| existing.id == id) {
            *existing = account.clone();
        } else {
            self.accounts.push(account.clone());
        }
        if let Err(error) = self.save_accounts() {
            if previous.is_none() {
                let _ = secrets.delete(&id);
                self.accounts.retain(|existing| existing.id != id);
            } else if let Some(previous) = previous {
                if let Some(password) = previous_password.as_deref() {
                    let _ = secrets.set(&id, password);
                } else {
                    let _ = secrets.delete(&id);
                }
                *self
                    .accounts
                    .iter_mut()
                    .find(|existing| existing.id == id)
                    .expect("existing account retained") = previous;
            }
            return Err(format!("账号设置保存失败：{error}"));
        }

        self.passwords.insert(id.clone(), password);
        let mailbox = self.mailboxes.entry(id.clone()).or_default();
        mailbox.credential_warning = (backend == SecretBackend::Plaintext)
            .then(|| "邮箱密码以明文保存在当前用户的本地文件中".to_owned());
        self.selected = Some(id.clone());
        self.email_draft.clear();
        self.password_draft.clear();
        self.adding = false;
        self.request_refresh(&account);
        Ok(())
    }

    pub(super) fn remove_account(&mut self, id: &str) -> Result<(), String> {
        let Some(index) = self.accounts.iter().position(|account| account.id == id) else {
            return Ok(());
        };
        let was_selected = self.selected.as_deref() == Some(id);
        let account = self.accounts.remove(index);
        if let Err(error) = self.save_accounts() {
            self.accounts.insert(index, account);
            return Err(format!("账号删除失败：{error}"));
        }
        self.passwords.remove(id);
        self.mailboxes.remove(id);
        let secret_cleanup_error = self
            .secrets
            .as_ref()
            .and_then(|secrets| secrets.delete(id).err())
            .map(|error| format!("账号已移除，但密码清理失败：{error}"));
        if was_selected {
            self.selected = self.accounts.first().map(|account| account.id.clone());
            if let Some(account) = self
                .selected
                .as_ref()
                .and_then(|id| self.accounts.iter().find(|account| &account.id == id))
                .cloned()
            {
                self.request_refresh(&account);
            }
        }
        secret_cleanup_error.map_or(Ok(()), Err)
    }
}

impl MailExtension {
    pub(super) fn set_provider(&mut self, host: &str) {
        self.server_draft = host.into();
        self.port_draft = "993".into();
    }
}

impl MailExtension {
    pub(super) fn load_accounts(
        &mut self,
        storage: ExtensionStorage,
        secrets: SecretStore,
    ) -> Result<(), String> {
        let configured = storage
            .config()
            .read_json(ACCOUNT_FILE)
            .map_err(|error| error.to_string())?;
        self.accounts = configured.unwrap_or_default();
        self.selected = self.accounts.first().map(|account| account.id.clone());
        self.mailboxes.clear();
        self.passwords.clear();
        for account in &self.accounts {
            let mailbox = self.mailboxes.entry(account.id.clone()).or_default();
            match secrets.get(&account.id) {
                Ok(Some(password)) => {
                    self.passwords.insert(account.id.clone(), password);
                    if secrets.backend(&account.id).ok().flatten() == Some(SecretBackend::Plaintext)
                    {
                        mailbox.credential_warning =
                            Some("邮箱密码以明文保存在当前用户的本地文件中".into());
                    }
                }
                Ok(None) => {
                    mailbox.error = Some("本地 Secret 文件中没有该账号密码，请重新添加账号".into())
                }
                Err(error) => mailbox.error = Some(format!("读取邮箱密码失败：{error}")),
            }
        }
        self.storage = Some(storage);
        self.secrets = Some(secrets);
        Ok(())
    }
}
