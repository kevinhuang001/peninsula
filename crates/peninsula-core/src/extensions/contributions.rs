use super::*;

pub(super) struct ContributionRun {
    pub(super) context: ExtensionContext,
    pub(super) last_update: Option<Instant>,
}

pub(super) struct ContributionRuntime {
    pub(super) catalog: ContributionCatalog,
    pub(super) registration_errors: HashMap<ExtensionId, String>,
    pub(super) preferences: BTreeMap<ExtensionId, bool>,
    pub(super) runs: HashMap<ExtensionId, ContributionRun>,
    pub(super) failures: HashMap<ExtensionId, String>,
    pub(super) generation: u64,
}

impl ContributionRuntime {
    pub(super) fn new(
        catalog: ContributionCatalog,
        preferences: BTreeMap<ExtensionId, bool>,
    ) -> Self {
        Self {
            catalog,
            preferences,
            registration_errors: HashMap::new(),
            runs: HashMap::new(),
            failures: HashMap::new(),
            generation: 0,
        }
    }
}

impl ExtensionManager {
    pub(super) fn sync_dynamic_contributions(&mut self, index: usize) {
        let instance = &self.instances[index];
        let Some((revision, snapshot)) = instance
            .runtime
            .dynamic_contributions(instance.dynamic_revision)
        else {
            return;
        };
        if self.replace_dynamic_snapshot(index, snapshot).is_ok() {
            self.instances[index].dynamic_revision = Some(revision);
        }
    }

    pub fn sync_external_contributions(
        &mut self,
        owner: &ExtensionId,
        snapshot: Vec<peninsula_contracts::ContributionDescriptor>,
    ) -> Result<(), String> {
        let index = self
            .owners
            .get(owner)
            .copied()
            .filter(|&index| self.instances[index].id == *owner)
            .ok_or("contribution owner is not registered")?;
        self.replace_dynamic_snapshot(index, snapshot)?;
        self.reconcile_contributions(index);
        Ok(())
    }

    fn replace_dynamic_snapshot(
        &mut self,
        index: usize,
        snapshot: Vec<peninsula_contracts::ContributionDescriptor>,
    ) -> Result<(), String> {
        let owner = self.registry.extensions()[index].id.clone();
        if self.registry.dynamic_entries(&owner) == snapshot {
            self.contributions.registration_errors.remove(&owner);
            return Ok(());
        }

        let mut next = self.registry.clone();
        let result = next
            .sync_dynamic(&owner, snapshot)
            .map_err(|error| error.to_string())
            .and_then(|_| {
                self.contributions
                    .catalog
                    .save(&next)
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = result {
            if self.contributions.registration_errors.get(&owner) != Some(&error) {
                peninsula_sdk::diagnostics::emit(
                    Some(&owner),
                    peninsula_sdk::diagnostics::Level::Error,
                    &format!("Unable to synchronize contributions: {error}"),
                );
                self.contributions
                    .registration_errors
                    .insert(owner, error.clone());
            }
            return Err(error);
        }

        let previous: Vec<_> = self
            .registry
            .dynamic_entries(&owner)
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        let mut removed = Vec::new();
        for id in previous {
            if next.get(&id).is_none() {
                removed.push(id.clone());
                self.stop_contribution(index, &id);
                self.contributions.failures.remove(&id);
                self.contributions.preferences.remove(&id);
            }
            self.owners.remove(&id);
            self.presentation.widgets.invalidate(&id);
        }
        for entry in next.dynamic_entries(&owner) {
            self.owners.insert(entry.id.clone(), index);
            self.presentation.widgets.invalidate(&entry.id);
        }
        self.presentation.capsules.invalidate(&index);
        self.registry = next;
        self.registry_revision = self.registry_revision.wrapping_add(1);
        self.contribution_revision = self.contribution_revision.wrapping_add(1);
        self.contributions.registration_errors.remove(&owner);
        self.configuration
            .errors
            .retain(|id, _| self.registry.owner(id).is_some());
        if let Err(error) = self.configuration.contributions.remove(&removed) {
            peninsula_sdk::diagnostics::emit(
                Some(&owner),
                peninsula_sdk::diagnostics::Level::Error,
                &format!("Unable to remove orphaned contribution settings: {error}"),
            );
        }
        self.load_contribution_settings(index);
        Ok(())
    }

    pub(super) fn load_contribution_settings(&mut self, index: usize) {
        for entry in &self.registry.extensions()[index].contributions {
            if !entry.settings.is_empty() {
                match self.configuration.contributions.load(entry) {
                    Ok(_) => {
                        self.configuration.errors.remove(&entry.id);
                    }
                    Err(error) => {
                        self.configuration.errors.insert(entry.id.clone(), error);
                    }
                }
            }
        }
    }

    pub fn configured_contribution_settings(&self, id: &ExtensionId) -> Option<&Settings> {
        if self.configuration.errors.contains_key(id) {
            return None;
        }
        self.configuration
            .contributions
            .values(self.registry.get(id)?)
    }

    pub fn update_contribution_settings(
        &mut self,
        id: &ExtensionId,
        values: Settings,
    ) -> Result<Option<String>, SettingsWriteError> {
        if let Some(error) = self.configuration.errors.get(id) {
            return Err(SettingsWriteError::Validation(error.clone()));
        }
        let descriptor = self.registry.get(id).ok_or_else(|| {
            SettingsWriteError::Validation("contribution is not registered".into())
        })?;
        let changed = self
            .configuration
            .contributions
            .update(descriptor, values)?;
        if !changed.is_empty() {
            self.contribution_revision = self.contribution_revision.wrapping_add(1);
        }
        if let Some(&owner) = self.owners.get(id) {
            self.reconcile_contributions(owner);
        }
        Ok(self.contributions.failures.get(id).cloned())
    }

    pub fn set_contribution_preference(&mut self, id: &ExtensionId, enabled: Option<bool>) {
        if self.contributions.preferences.get(id).copied() == enabled {
            return;
        }
        if let Some(enabled) = enabled {
            self.contributions.preferences.insert(id.clone(), enabled);
        } else {
            self.contributions.preferences.remove(id);
        }
        self.contributions.failures.remove(id);
        if let Some(&owner) = self.owners.get(id) {
            self.reconcile_contributions(owner);
        }
    }

    pub(super) fn reconcile_contributions(&mut self, owner: usize) {
        let descriptor = &self.registry.extensions()[owner];
        let extension_id = descriptor.id.clone();
        let mut consumers = BTreeMap::new();
        let mut resources = std::collections::BTreeSet::new();
        if self.instances[owner].state == LifecycleState::Running {
            for entry in descriptor.contributions.iter().filter(|entry| {
                matches!(
                    entry.kind,
                    ContributionKind::Capsule
                        | ContributionKind::Widget
                        | ContributionKind::Notification
                ) && self
                    .contributions
                    .preferences
                    .get(&entry.id)
                    .copied()
                    .unwrap_or(entry.default_enabled)
                    && !self.configuration.errors.contains_key(&entry.id)
                    && !self.contributions.failures.contains_key(&entry.id)
                    && (!entry.requires_setup || {
                        let values = self.configuration.contributions.values(*entry);
                        if entry
                            .settings
                            .iter()
                            .any(|field| field.activation.is_some())
                        {
                            entry.settings.iter().all(|field| {
                                field.activation.is_none()
                                    || values
                                        .and_then(|settings| settings.get(&field.key))
                                        .or(field.default.as_ref())
                                        .is_some_and(|value| field.activation_ready(value))
                            })
                        } else {
                            self.instances[owner].runtime.contribution_setup_complete(
                                &entry.id,
                                values.unwrap_or(&Settings::new()),
                            )
                        }
                    })
            }) {
                consumers.insert(entry.id.clone(), entry.dependencies.clone());
                resources.extend(entry.dependencies.iter().cloned());
            }
        }
        let mut removed: Vec<_> = self.instances[owner]
            .active_contributions
            .keys()
            .filter(|id| !consumers.contains_key(*id) && !resources.contains(*id))
            .cloned()
            .collect();
        removed.sort_by_key(|id| {
            self.registry
                .get(id)
                .is_some_and(|entry| entry.kind == ContributionKind::BackgroundService)
        });
        for id in removed {
            self.stop_contribution(owner, &id);
        }

        let mut next = BTreeMap::new();
        for id in resources {
            if self.start_contribution(owner, &id) {
                next.insert(id.clone(), self.contribution_values(&id));
            }
        }
        let mut used_resources = std::collections::BTreeSet::new();
        for (id, dependencies) in consumers {
            if dependencies
                .iter()
                .all(|resource| next.contains_key(resource))
                && self.start_contribution(owner, &id)
            {
                used_resources.extend(dependencies);
                next.insert(id.clone(), self.contribution_values(&id));
            }
        }
        let idle_resources: Vec<_> = next
            .keys()
            .filter(|id| {
                self.registry
                    .get(id)
                    .is_some_and(|entry| entry.kind == ContributionKind::BackgroundService)
                    && !used_resources.contains(*id)
            })
            .cloned()
            .collect();
        for id in idle_resources {
            self.stop_contribution(owner, &id);
            next.remove(&id);
        }
        let instance = &mut self.instances[owner];
        let previous = &mut instance.active_contributions;
        if *previous != next {
            for id in previous.keys().chain(next.keys()) {
                self.presentation.widgets.invalidate(id);
            }
            self.presentation.capsules.invalidate(&owner);
            *previous = next;
            instance.runtime.on_contribution_state(
                &self.context.scoped_at(&extension_id, instance.generation),
                previous,
            );
        }
    }

    fn start_contribution(&mut self, owner: usize, id: &ExtensionId) -> bool {
        if self.contributions.runs.contains_key(id) {
            return true;
        }
        if !self.context.can_start_tasks(id) || self.contributions.failures.contains_key(id) {
            return false;
        }
        self.contributions.generation += 1;
        let context = self.context.scoped_contribution(
            &self.registry.extensions()[owner].id,
            id,
            self.contributions.generation,
        );
        match self.instances[owner]
            .runtime
            .on_contribution_start(&context, id)
        {
            Ok(()) => {
                self.contributions.runs.insert(
                    id.clone(),
                    ContributionRun {
                        context,
                        last_update: None,
                    },
                );
                self.contribution_revision = self.contribution_revision.wrapping_add(1);
                true
            }
            Err(error) => {
                context.tasks().cancel();
                let _ = self.instances[owner]
                    .runtime
                    .on_contribution_stop(&context, id);
                self.context.shutdown_tasks(&context);
                self.contributions.failures.insert(id.clone(), error);
                false
            }
        }
    }

    pub(super) fn stop_contribution(&mut self, owner: usize, id: &ExtensionId) {
        let Some(run) = self.contributions.runs.remove(id) else {
            return;
        };
        self.contribution_revision = self.contribution_revision.wrapping_add(1);
        let prefix = format!("{id}::{}::", run.context.generation());
        let mut canceled = Vec::new();
        self.instances[owner].owned_tasks.retain(|key| {
            if key.starts_with(&prefix) {
                canceled.push(key.clone());
                false
            } else {
                true
            }
        });
        if !canceled.is_empty() {
            self.startup_output.push(ExtensionOutput {
                cancel_tasks: canceled,
                ..Default::default()
            });
        }
        run.context.tasks().cancel();
        let stopped = self.instances[owner]
            .runtime
            .on_contribution_stop(&run.context, id);
        if !self.context.shutdown_tasks(&run.context) {
            self.contributions
                .failures
                .insert(id.clone(), "后台任务未在停止时限内退出".into());
        } else if let Err(error) = stopped {
            self.contributions.failures.insert(id.clone(), error);
        }
    }

    fn contribution_values(&self, id: &ExtensionId) -> Settings {
        self.configured_contribution_settings(id)
            .cloned()
            .unwrap_or_else(|| {
                self.registry
                    .get(id)
                    .map(SettingsStore::defaults)
                    .unwrap_or_default()
            })
    }

    pub fn contribution_running(&self, id: &ExtensionId) -> bool {
        self.contributions.runs.contains_key(id)
    }

    pub fn accepts_notification(&self, id: &ExtensionId) -> bool {
        self.contribution_running(id)
            && self
                .registry
                .get(id)
                .is_some_and(|entry| entry.kind == ContributionKind::Notification)
    }
}
