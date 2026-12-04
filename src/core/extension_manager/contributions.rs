use super::*;

impl ExtensionManager {
    pub(super) fn sync_dynamic_contributions(&mut self, index: usize) {
        let Some(snapshot) = self.instances[index].runtime.dynamic_contributions() else {
            return;
        };
        self.replace_dynamic_snapshot(index, snapshot);
    }

    pub(crate) fn sync_external_contributions(
        &mut self,
        owner: &ExtensionId,
        snapshot: Vec<crate::contracts::ContributionDescriptor>,
    ) {
        let Some(&index) = self.owners.get(owner) else {
            return;
        };
        if self.registry.extensions()[index].id == *owner {
            self.replace_dynamic_snapshot(index, snapshot);
            self.reconcile_contributions(index);
        }
    }

    fn replace_dynamic_snapshot(
        &mut self,
        index: usize,
        snapshot: Vec<crate::contracts::ContributionDescriptor>,
    ) {
        let owner = self.registry.extensions()[index].id.clone();
        if self.registry.dynamic_entries(&owner) == snapshot {
            self.registration_errors.remove(&owner);
            return;
        }

        let mut next = self.registry.clone();
        let result = next
            .sync_dynamic(&owner, snapshot)
            .map_err(|error| error.to_string())
            .and_then(|_| self.catalog.save(&next).map_err(|error| error.to_string()));
        if let Err(error) = result {
            if self.registration_errors.get(&owner) != Some(&error) {
                crate::sdk::diagnostics::emit(
                    Some(&owner),
                    crate::sdk::diagnostics::Level::Error,
                    &format!("Unable to synchronize contributions: {error}"),
                );
                self.registration_errors.insert(owner, error);
            }
            return;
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
                self.contribution_failures.remove(&id);
                self.contribution_preferences.remove(&id);
            }
            self.owners.remove(&id);
            self.widget_cache.invalidate(&id);
        }
        for entry in next.dynamic_entries(&owner) {
            self.owners.insert(entry.id.clone(), index);
            self.widget_cache.invalidate(&entry.id);
        }
        self.capsule_cache.invalidate(&index);
        self.registry = next;
        self.registration_errors.remove(&owner);
        self.settings_errors
            .retain(|id, _| self.registry.owner(id).is_some());
        if let Err(error) = self.contribution_settings.remove(&removed) {
            crate::sdk::diagnostics::emit(
                Some(&owner),
                crate::sdk::diagnostics::Level::Error,
                &format!("Unable to remove orphaned contribution settings: {error}"),
            );
        }
        self.load_contribution_settings(index);
    }

    pub(super) fn load_contribution_settings(&mut self, index: usize) {
        for entry in &self.registry.extensions()[index].contributions {
            if !entry.settings.is_empty() {
                match self.contribution_settings.load(entry) {
                    Ok(_) => {
                        self.settings_errors.remove(&entry.id);
                    }
                    Err(error) => {
                        self.settings_errors.insert(entry.id.clone(), error);
                    }
                }
            }
        }
    }

    pub fn configured_contribution_settings(&self, id: &ExtensionId) -> Option<&Settings> {
        if self.settings_errors.contains_key(id) {
            return None;
        }
        self.contribution_settings.values(self.registry.get(id)?)
    }

    pub fn update_contribution_settings(
        &mut self,
        id: &ExtensionId,
        values: Settings,
    ) -> Result<(), String> {
        if let Some(error) = self.settings_errors.get(id) {
            return Err(error.clone());
        }
        let descriptor = self
            .registry
            .get(id)
            .ok_or("contribution is not registered")?;
        self.contribution_settings.update(descriptor, values)?;
        if let Some(&owner) = self.owners.get(id) {
            self.reconcile_contributions(owner);
        }
        Ok(())
    }

    pub fn apply_contribution_preferences(&mut self, preferences: BTreeMap<ExtensionId, bool>) {
        if self.contribution_preferences != preferences {
            self.contribution_failures
                .retain(|id, _| self.contribution_preferences.get(id) == preferences.get(id));
            self.contribution_preferences = preferences;
            for owner in 0..self.instances.len() {
                self.reconcile_contributions(owner);
            }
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
                    .contribution_preferences
                    .get(&entry.id)
                    .copied()
                    .unwrap_or(entry.default_enabled)
                    && !self.settings_errors.contains_key(&entry.id)
                    && !self.contribution_failures.contains_key(&entry.id)
                    && (!entry.requires_setup || {
                        let values = self.contribution_settings.values(*entry);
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
                self.widget_cache.invalidate(id);
            }
            self.capsule_cache.invalidate(&owner);
            *previous = next;
            instance.runtime.on_contribution_state(
                &self.context.scoped_at(&extension_id, instance.generation),
                previous,
            );
        }
    }

    fn start_contribution(&mut self, owner: usize, id: &ExtensionId) -> bool {
        if self.contribution_runs.contains_key(id) {
            return true;
        }
        if !self.context.can_start_tasks(id) || self.contribution_failures.contains_key(id) {
            return false;
        }
        self.contribution_generation += 1;
        let context = self.context.scoped_contribution(
            &self.registry.extensions()[owner].id,
            id,
            self.contribution_generation,
        );
        match self.instances[owner]
            .runtime
            .on_contribution_start(&context, id)
        {
            Ok(()) => {
                self.contribution_runs.insert(
                    id.clone(),
                    ContributionRun {
                        context,
                        last_update: None,
                    },
                );
                true
            }
            Err(error) => {
                context.sdk().tasks().cancel();
                let _ = self.instances[owner]
                    .runtime
                    .on_contribution_stop(&context, id);
                self.context.shutdown_tasks(&context);
                self.contribution_failures.insert(id.clone(), error);
                false
            }
        }
    }

    pub(super) fn stop_contribution(&mut self, owner: usize, id: &ExtensionId) {
        let Some(run) = self.contribution_runs.remove(id) else {
            return;
        };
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
        run.context.sdk().tasks().cancel();
        let stopped = self.instances[owner]
            .runtime
            .on_contribution_stop(&run.context, id);
        if !self.context.shutdown_tasks(&run.context) {
            self.contribution_failures
                .insert(id.clone(), "后台任务未在停止时限内退出".into());
        } else if let Err(error) = stopped {
            self.contribution_failures.insert(id.clone(), error);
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
        self.contribution_runs.contains_key(id)
    }

    pub fn accepts_notification(&self, id: &ExtensionId) -> bool {
        self.contribution_running(id)
            && self
                .registry
                .get(id)
                .is_some_and(|entry| entry.kind == ContributionKind::Notification)
    }
}
