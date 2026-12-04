use super::lifecycle_records::ExtensionLifecycleRecord;
use super::*;

impl ExtensionManager {
    pub fn state(&self, id: &ExtensionId) -> Option<LifecycleState> {
        self.owners
            .get(id)
            .map(|&owner| self.instances[owner].state)
    }
    pub fn desired_enabled(&self, id: &ExtensionId) -> bool {
        self.lifecycle
            .record(id)
            .map(|record| record.enabled)
            .unwrap_or_else(|| {
                self.registry
                    .extension(id)
                    .is_some_and(|descriptor| descriptor.default_enabled)
            })
    }

    pub fn running(&self, id: &ExtensionId) -> bool {
        self.owners
            .get(id)
            .is_some_and(|&owner| self.instances[owner].state == LifecycleState::Running)
    }
    pub fn status(&self, id: &ExtensionId) -> String {
        if let Some(failure) = self
            .lifecycle
            .record(id)
            .and_then(|r| r.last_failure.as_ref())
        {
            return failure.clone();
        }
        if self.running(id) {
            if let Some(message) = self
                .owners
                .get(id)
                .and_then(|&owner| self.instances[owner].runtime.status_message())
            {
                return message;
            }
        }
        match self.state(id) {
            Some(LifecycleState::Running) => "运行中",
            Some(LifecycleState::Starting) => "启动中",
            Some(LifecycleState::Stopping) => "停止中",
            Some(LifecycleState::Registered) => "已注册",
            _ => "已停止",
        }
        .into()
    }
    pub fn set_motion_policy(&mut self, policy: peninsula_contracts::mascot::MotionPolicy) {
        if self.motion_policy != policy {
            self.motion_policy = policy;
            for (owner, instance) in self.instances.iter_mut().enumerate() {
                instance.runtime.set_motion_policy(policy);
                self.presentation.capsules.invalidate(&owner);
            }
            for c in self.registry.by_kind(ContributionKind::Widget) {
                self.presentation.widgets.invalidate(&c.id);
            }
        }
    }
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
    pub(super) fn start_enabled_extensions(&mut self) {
        for descriptor in self.registry.extensions().to_vec() {
            let enabled = self
                .lifecycle
                .record(&descriptor.id)
                .map_or(descriptor.default_enabled, |r| r.enabled);
            if enabled {
                if let Err(error) = self.set_enabled(&descriptor.id, true) {
                    peninsula_sdk::diagnostics::emit(
                        Some(&descriptor.id),
                        peninsula_sdk::diagnostics::Level::Error,
                        &error,
                    );
                }
            }
        }
    }
    pub fn set_enabled(&mut self, id: &ExtensionId, enabled: bool) -> Result<(), String> {
        let owner = *self.owners.get(id).ok_or("unknown extension")?;
        let descriptor = self.registry.extensions()[owner].clone();
        let id = descriptor.id.clone();
        if self.running(&id) == enabled && self.desired_enabled(&id) == enabled {
            return Ok(());
        }
        if enabled {
            if !self.context.can_start_tasks(&id) {
                return Err("上一代扩展任务尚未退出".into());
            }
            for entry in &descriptor.contributions {
                self.contributions.failures.remove(&entry.id);
            }
            self.instances[owner].generation += 1;
            self.instances[owner].dynamic_revision = None;
        }
        let context = self
            .context
            .scoped_at(&id, self.instances[owner].generation);
        let previous = self.lifecycle.record(&id).cloned();
        self.instances[owner].state = if enabled {
            LifecycleState::Starting
        } else {
            LifecycleState::Stopping
        };
        if !enabled {
            self.setting_searches.cancel_owner(&id);
            self.reconcile_contributions(owner);
        }
        let extension = &mut self.instances[owner].runtime;
        let mut configured = None;
        let mut result = if enabled {
            if let Some(settings) = self.configuration.effective.get(&id) {
                let output =
                    extension.on_settings_changed(&context, &id, settings, ReloadPolicy::Live);
                configured = Some(output);
            }
            let prepare = if previous.as_ref().is_none_or(|r| !r.initialized) {
                extension.on_install(&context)
            } else {
                Ok(())
            };
            prepare
                .and_then(|()| extension.on_enable(&context))
                .and_then(|()| extension.on_start(&context))
        } else {
            extension
                .on_stop(&context)
                .and_then(|()| extension.on_disable(&context))
        };
        if result.is_err() && enabled {
            let _ = extension.on_stop(&context);
            let _ = extension.on_disable(&context);
        }
        if (!enabled || result.is_err()) && !self.context.shutdown_tasks(&context) {
            result = Err("扩展后台任务未在停止时限内退出".into());
        }
        self.instances[owner].state = if result.is_err() {
            LifecycleState::Failed
        } else if enabled {
            LifecycleState::Running
        } else {
            LifecycleState::Stopped
        };
        if self.instances[owner].state != LifecycleState::Running {
            self.prompts.cancel_owner(&id);
            self.setting_searches.cancel_owner(&id);
        }
        if self.instances[owner].state == LifecycleState::Running {
            self.sync_dynamic_contributions(owner);
            self.reconcile_contributions(owner);
            if let Some(output) = configured {
                let output = self.track_output(owner, output);
                self.startup_output.push(output);
            }
        }
        self.instances[owner].last_update = None;
        if self.instances[owner].state != LifecycleState::Running {
            self.startup_output.push(ExtensionOutput {
                cancel_tasks: self.instances[owner].owned_tasks.drain().collect(),
                ..Default::default()
            });
        }
        for c in &descriptor.contributions {
            self.presentation.widgets.invalidate(&c.id);
        }
        self.presentation.capsules.invalidate(&owner);
        let record = ExtensionLifecycleRecord {
            version: descriptor.version,
            enabled,
            initialized: result.is_ok() || previous.as_ref().is_some_and(|r| r.initialized),
            last_result: if enabled { "on_start" } else { "on_stop" }.into(),
            last_failure: result.as_ref().err().cloned(),
        };
        self.contribution_revision = self.contribution_revision.wrapping_add(1);
        self.lifecycle.set(id, record).map_err(|e| e.to_string())?;
        result
    }
}
