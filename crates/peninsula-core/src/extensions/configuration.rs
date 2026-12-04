use super::*;
use std::path::Path;

pub(super) struct ExtensionConfiguration {
    pub(super) extensions: SettingsStore,
    pub(super) contributions: SettingsStore,
    pub(super) effective: HashMap<ExtensionId, Settings>,
    pub(super) errors: HashMap<ExtensionId, String>,
}

impl ExtensionConfiguration {
    pub(super) fn open(config_dir: &Path) -> Self {
        Self {
            errors: HashMap::new(),
            extensions: SettingsStore::open(config_dir.join("extension-settings.json")),
            contributions: SettingsStore::open(config_dir.join("contribution-settings.json")),
            effective: HashMap::new(),
        }
    }
}
use peninsula_contracts::DiagnosticCheck;

#[derive(Debug, Default)]
pub struct SettingsUpdate {
    pub output: ExtensionOutput,
    pub restart_required: bool,
    pub runtime_failure: Option<String>,
}

impl ExtensionManager {
    pub fn configured_settings(&self, id: &ExtensionId) -> Option<&Settings> {
        self.configuration
            .extensions
            .values(self.registry.extension(id)?)
            .or_else(|| self.configuration.effective.get(id))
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
                peninsula_contracts::DiagnosticStatus::Failed,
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
            .contributions
            .registration_errors
            .get(&self.registry.extensions()[owner].id)
        {
            checks.push(DiagnosticCheck::new(
                "contribution-registration",
                "动态能力注册",
                peninsula_contracts::DiagnosticStatus::Failed,
                error.clone(),
                Some("检查扩展提供的能力 ID、配置结构和目录写入权限。"),
            ));
        }
        let descriptor = &self.registry.extensions()[owner];
        for id in std::iter::once(&descriptor.id)
            .chain(descriptor.contributions.iter().map(|entry| &entry.id))
        {
            if let Some(error) = self.contributions.failures.get(id) {
                checks.push(DiagnosticCheck::new(
                    &format!("runtime:{id}"),
                    "能力运行状态",
                    peninsula_contracts::DiagnosticStatus::Failed,
                    error.clone(),
                    Some("检查后台任务，关闭后重新启用对应能力。"),
                ));
            }
            if let Some(error) = self.configuration.errors.get(id) {
                checks.push(DiagnosticCheck::new(
                    &format!("settings:{id}"),
                    "配置读取",
                    peninsula_contracts::DiagnosticStatus::Failed,
                    error.clone(),
                    Some("检查配置文件是否完整，以及当前版本是否支持该配置。"),
                ));
            }
        }
        checks.extend(self.instances[owner].runtime.doctor());
        checks
    }

    pub fn update_settings(
        &mut self,
        id: &ExtensionId,
        values: Settings,
    ) -> Result<SettingsUpdate, SettingsWriteError> {
        let (Some(&owner), Some(descriptor)) = (self.owners.get(id), self.registry.extension(id))
        else {
            return Err(SettingsWriteError::Validation(format!(
                "settings owner {id} is not registered"
            )));
        };
        if descriptor.settings.is_empty() && values.is_empty() {
            return Ok(SettingsUpdate::default());
        }
        let changed = self.configuration.extensions.update(descriptor, values)?;
        if changed.is_empty() {
            return Ok(SettingsUpdate::default());
        }
        self.configuration.errors.remove(id);
        let effective = self.configuration.effective.entry(id.clone()).or_default();
        let saved = self
            .configuration
            .extensions
            .values(descriptor)
            .expect("settings just saved");
        let restart_required = changed
            .iter()
            .any(|(_, policy)| *policy == ReloadPolicy::Restart);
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
            return Ok(SettingsUpdate {
                restart_required,
                ..Default::default()
            });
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
                self.contributions.failures.remove(&active_id);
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
        let output = self.track_output(owner, output);
        let runtime_failure = (policy == ReloadPolicy::Reload)
            .then(|| {
                self.registry.extensions()[owner]
                    .contributions
                    .iter()
                    .find_map(|entry| self.contributions.failures.get(&entry.id).cloned())
            })
            .flatten();
        Ok(SettingsUpdate {
            output,
            restart_required,
            runtime_failure,
        })
    }
}
