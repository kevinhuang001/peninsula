use super::*;
use crate::contracts::DiagnosticCheck;

impl ExtensionManager {
    pub fn configured_settings(&self, id: &ExtensionId) -> Option<&Settings> {
        self.settings
            .values(self.registry.extension(id)?)
            .or_else(|| self.effective_settings.get(id))
    }

    pub fn doctor(&self, id: &ExtensionId) -> Vec<DiagnosticCheck> {
        let Some(&owner) = self.owners.get(id) else {
            return vec![DiagnosticCheck::unknown(
                "extension-registration",
                "扩展注册",
                "扩展未注册。",
            )];
        };
        let mut checks = vec![match self.instances[owner].state {
            LifecycleState::Running => {
                DiagnosticCheck::passed("extension-runtime", "扩展运行状态", "扩展正在运行。")
            }
            LifecycleState::Failed => DiagnosticCheck::new(
                "extension-runtime",
                "扩展运行状态",
                crate::contracts::DiagnosticStatus::Failed,
                self.status(id),
                Some("检查扩展报错信息，并修复所列依赖或配置。"),
            ),
            _ => DiagnosticCheck::unknown(
                "extension-runtime",
                "扩展运行状态",
                "扩展当前未运行，依赖项尚未完成检查。",
            ),
        }];
        if let Some(error) = self
            .registration_errors
            .get(&self.registry.extensions()[owner].id)
        {
            checks.push(DiagnosticCheck::new(
                "contribution-registration",
                "动态能力注册",
                crate::contracts::DiagnosticStatus::Failed,
                error.clone(),
                Some("检查扩展提供的能力 ID、配置结构和目录写入权限。"),
            ));
        }
        let descriptor = &self.registry.extensions()[owner];
        for id in std::iter::once(&descriptor.id)
            .chain(descriptor.contributions.iter().map(|entry| &entry.id))
        {
            if let Some(error) = self.contribution_failures.get(id) {
                checks.push(DiagnosticCheck::new(
                    &format!("runtime:{id}"),
                    "能力运行状态",
                    crate::contracts::DiagnosticStatus::Failed,
                    error.clone(),
                    Some("检查后台任务，关闭后重新启用对应能力。"),
                ));
            }
            if let Some(error) = self.settings_errors.get(id) {
                checks.push(DiagnosticCheck::new(
                    &format!("settings:{id}"),
                    "配置读取",
                    crate::contracts::DiagnosticStatus::Failed,
                    error.clone(),
                    Some("检查配置文件是否完整，以及当前版本是否支持该配置。"),
                ));
            }
        }
        checks.extend(self.instances[owner].runtime.doctor());
        checks
    }

    pub fn search_setting(
        &mut self,
        id: &ExtensionId,
        setting_key: &str,
        query: &str,
    ) -> Result<(), String> {
        let owner = *self
            .owners
            .get(id)
            .ok_or_else(|| format!("settings owner {id} is not registered"))?;
        let descriptor = self
            .registry
            .extension(id)
            .ok_or_else(|| format!("settings owner {id} is not registered"))?;
        let field = descriptor
            .settings
            .iter()
            .find(|field| field.key == setting_key)
            .ok_or_else(|| format!("unknown search setting {setting_key}"))?;
        let search = field
            .search
            .as_ref()
            .ok_or_else(|| format!("setting {setting_key} does not declare search"))?;
        let query = query.trim();
        if query.chars().count() < search.min_query_chars {
            self.setting_searches
                .remove(&(id.clone(), setting_key.to_owned()));
            return Ok(());
        }
        let task = self.instances[owner]
            .runtime
            .setting_search(&search.provider, query)
            .ok_or_else(|| format!("search provider {} is unavailable", search.provider))?;
        if self.instances[owner].state != LifecycleState::Running {
            return Err("扩展已停用".into());
        }
        let key = (id.clone(), setting_key.to_owned());
        self.setting_searches.remove(&key);
        let cancellation = crate::sdk::tasks::CancellationToken::default();
        let cancel = cancellation.clone();
        let (sender, receiver) = mpsc::channel();
        self.context
            .scoped_at(id, self.instances[owner].generation)
            .sdk()
            .tasks()
            .spawn(format!("settings-search-{id}"), move |scope| {
                if !scope.is_cancelled() {
                    let _ = sender.send(task(cancel));
                }
            })
            .map_err(|error| format!("unable to start setting search: {error}"))?;
        self.setting_searches.insert(
            key,
            SettingSearchJob {
                cancellation,
                query: query.to_owned(),
                receiver,
            },
        );
        Ok(())
    }

    pub fn take_setting_search_results(&mut self) -> Vec<SettingSearchResult> {
        let keys: Vec<_> = self.setting_searches.keys().cloned().collect();
        let mut finished = Vec::new();
        let mut remove = Vec::new();
        for key in keys {
            let Some(job) = self.setting_searches.get(&key) else {
                continue;
            };
            match job.receiver.try_recv() {
                Ok(result) => {
                    finished.push(SettingSearchResult {
                        extension_id: key.0.clone(),
                        setting_key: key.1.clone(),
                        query: job.query.clone(),
                        result,
                    });
                    remove.push(key);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    finished.push(SettingSearchResult {
                        extension_id: key.0.clone(),
                        setting_key: key.1.clone(),
                        query: job.query.clone(),
                        result: Err("搜索任务意外结束".into()),
                    });
                    remove.push(key);
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        for key in remove {
            self.setting_searches.remove(&key);
        }
        finished
    }

    pub fn has_setting_searches(&self) -> bool {
        !self.setting_searches.is_empty()
    }

    pub fn update_settings(
        &mut self,
        id: &ExtensionId,
        values: Settings,
    ) -> Result<ExtensionOutput, String> {
        let (Some(&owner), Some(descriptor)) = (self.owners.get(id), self.registry.extension(id))
        else {
            return Err(format!("settings owner {id} is not registered"));
        };
        if descriptor.settings.is_empty() && values.is_empty() {
            return Ok(ExtensionOutput::default());
        }
        let changed = self.settings.update(descriptor, values)?;
        if changed.is_empty() {
            return Ok(ExtensionOutput::default());
        }
        self.settings_errors.remove(id);
        let effective = self.effective_settings.entry(id.clone()).or_default();
        let saved = self
            .settings
            .values(descriptor)
            .expect("settings just saved");
        let mut policy = None;
        for (key, reload) in changed {
            if reload != ReloadPolicy::Restart {
                effective.insert(key.clone(), saved[&key].clone());
                if policy.is_none() || reload == ReloadPolicy::Reload {
                    policy = Some(reload);
                }
            }
        }
        let Some(policy) = policy else {
            return Ok(ExtensionOutput::default());
        };
        let effective = effective.clone();
        if policy == ReloadPolicy::Reload && self.instances[owner].state == LifecycleState::Running
        {
            let ids: Vec<_> = self.instances[owner]
                .active_contributions
                .keys()
                .cloned()
                .collect();
            for active_id in ids {
                self.stop_contribution(owner, &active_id);
                self.contribution_failures.remove(&active_id);
            }
        }
        let mut output = if self.instances[owner].state == LifecycleState::Running {
            let instance = &mut self.instances[owner];
            instance.runtime.on_settings_changed(
                &self.context.scoped_at(id, instance.generation),
                id,
                &effective,
                policy,
            )
        } else {
            ExtensionOutput::default()
        };
        output.invalidated.push(id.clone());
        Ok(self.track_output(owner, output))
    }
}
