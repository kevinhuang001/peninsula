use super::*;

impl ExtensionManager {
    pub fn next_wake(
        &self,
        now: Instant,
        capsule_visible: bool,
        active_widget: Option<&ExtensionId>,
    ) -> Option<Instant> {
        let mut wake = active_widget.and_then(|id| self.presentation.widgets.refresh_at(id));
        wake = wake.into_iter().chain(self.prompts.next_wake(now)).min();
        for owner in 0..self.instances.len() {
            if self.instances[owner].state != LifecycleState::Running {
                continue;
            }
            let due = match self.registry.extensions()[owner].execution_policy {
                peninsula_contracts::ExecutionPolicy::Interval(interval) => {
                    Some(self.instances[owner].last_update.unwrap_or(now) + interval)
                }
                peninsula_contracts::ExecutionPolicy::WhenVisible if self.visible => {
                    Some(now + Duration::from_secs(1))
                }
                _ => None,
            };
            wake = wake.into_iter().chain(due).min();
            if capsule_visible {
                wake = wake
                    .into_iter()
                    .chain(self.presentation.capsules.refresh_at(&owner))
                    .min();
            }
        }
        for (id, run) in &self.contributions.runs {
            use peninsula_contracts::ExecutionPolicy::*;
            let due = match self.registry.get(id).map(|entry| entry.execution_policy) {
                Some(Interval(interval)) => Some(run.last_update.unwrap_or(now) + interval),
                Some(WhenVisible) if self.visible => Some(now + Duration::from_secs(1)),
                Some(OnEnable) if run.last_update.is_none() => Some(now),
                _ => None,
            };
            wake = wake.into_iter().chain(due).min();
        }
        wake
    }

    pub(super) fn track_output(
        &mut self,
        owner: usize,
        output: ExtensionOutput,
    ) -> ExtensionOutput {
        let id = self.registry.extensions()[owner].id.clone();
        self.track_scoped_output(owner, &id, self.instances[owner].generation, output)
    }

    pub(super) fn track_scoped_output(
        &mut self,
        owner: usize,
        source: &ExtensionId,
        generation: u64,
        mut output: ExtensionOutput,
    ) -> ExtensionOutput {
        let id = self.registry.extensions()[owner].id.clone();
        if self.instances[owner].state == LifecycleState::Running {
            self.sync_dynamic_contributions(owner);
            self.reconcile_contributions(owner);
        }
        if source != &id
            && !self
                .contributions
                .runs
                .get(source)
                .is_some_and(|run| run.context.generation() == generation)
        {
            return ExtensionOutput::default();
        }
        for task in &mut output.schedule {
            task.task_id = format!("{source}::{generation}::{}", task.task_id);
            self.instances[owner]
                .owned_tasks
                .insert(task.task_id.clone());
        }
        for task in &mut output.cancel_tasks {
            *task = format!("{source}::{generation}::{task}");
            self.instances[owner].owned_tasks.remove(task);
        }
        output.notifications.retain(|n| {
            self.accepts_notification(&n.source_id)
                && self
                    .registry
                    .owner(&n.source_id)
                    .is_some_and(|d| d.id == id)
                && self.instances[owner]
                    .runtime
                    .handles_notification(&n.source_id)
        });
        output.resolved_notifications.retain(|key| {
            self.registry
                .owner(&key.source_extension_id)
                .is_some_and(|descriptor| descriptor.id == id)
        });
        output.prompts.retain(|prompt| {
            prompt.source_extension_id == id
                && self.registry.get(&prompt.contribution_id).is_some_and(|c| {
                    c.kind == ContributionKind::Prompt
                        && self
                            .registry
                            .owner(&c.id)
                            .is_some_and(|owner| owner.id == id)
                })
                && prompt.duration > Duration::ZERO
                && prompt.min_width.is_finite()
                && prompt.preferred_width.is_finite()
                && prompt.min_width > 0.0
                && prompt.preferred_width >= prompt.min_width
                && serde_json::to_vec(&prompt.content)
                    .is_ok_and(|encoded| encoded.len() <= 64 * 1024)
        });
        let prompts = std::mem::take(&mut output.prompts);
        for prompt in prompts {
            output.invalidated.push(prompt.contribution_id.clone());
            self.prompts.push(prompt);
        }
        output
    }

    pub fn update(&mut self, now: Instant) -> Vec<ExtensionOutput> {
        self.context.reap_tasks();
        let mut outputs = std::mem::take(&mut self.startup_output);
        for owner in 0..self.instances.len() {
            if self.instances[owner].state != LifecycleState::Running {
                continue;
            }
            let due = match self.registry.extensions()[owner].execution_policy {
                peninsula_contracts::ExecutionPolicy::EventDriven => false,
                peninsula_contracts::ExecutionPolicy::WhenVisible => self.visible,
                peninsula_contracts::ExecutionPolicy::OnEnable => {
                    self.instances[owner].last_update.is_none()
                }
                peninsula_contracts::ExecutionPolicy::Interval(d) => self.instances[owner]
                    .last_update
                    .is_none_or(|last| now.saturating_duration_since(last) >= d),
            };
            if due {
                let output = self.instances[owner].runtime.update(now);
                self.instances[owner].last_update = Some(now);
                outputs.push(self.track_output(owner, output));
            }
        }
        let due: Vec<_> = self
            .contributions
            .runs
            .iter_mut()
            .filter_map(|(id, run)| {
                use peninsula_contracts::ExecutionPolicy::*;
                let due = match self.registry.get(id)?.execution_policy {
                    EventDriven => false,
                    WhenVisible => self.visible,
                    OnEnable => run.last_update.is_none(),
                    Interval(duration) => run
                        .last_update
                        .is_none_or(|last| now.saturating_duration_since(last) >= duration),
                };
                if !due {
                    return None;
                }
                run.last_update = Some(now);
                Some((self.owners[id], id.clone(), run.context.clone()))
            })
            .collect();
        for (owner, id, context) in due {
            if self
                .contributions
                .runs
                .get(&id)
                .is_some_and(|run| run.context.generation() == context.generation())
            {
                let output = self.instances[owner]
                    .runtime
                    .on_contribution_update(&context, &id, now);
                outputs.push(self.track_scoped_output(owner, &id, context.generation(), output));
            }
        }
        outputs
    }

    pub fn on_event(
        &mut self,
        event: &peninsula_contracts::Event,
        now: Instant,
    ) -> Vec<ExtensionOutput> {
        use peninsula_contracts::Event;
        if let Event::Custom(task) = event {
            if let Some((id, generation, local)) = task_owner(task) {
                let Some(&owner) = self.owners.get(&id) else {
                    return Vec::new();
                };
                if self.instances[owner].state != LifecycleState::Running
                    || !self.instances[owner].owned_tasks.remove(task)
                {
                    return Vec::new();
                }
                let local = Event::Custom(local.into());
                if self.registry.extensions()[owner].id == id
                    && self.instances[owner].generation == generation
                {
                    let output = self.instances[owner].runtime.on_event(&local, now);
                    return vec![self.track_output(owner, output)];
                }
                return self
                    .contribution_event(&id, Some(generation), &local, now)
                    .into_iter()
                    .collect();
            }
        }

        let mut outputs = Vec::new();
        let subscribers: Vec<_> = self
            .contributions
            .runs
            .keys()
            .filter(|id| {
                self.registry
                    .get(id)
                    .is_some_and(|entry| entry.events.contains(event))
            })
            .cloned()
            .collect();
        for id in subscribers {
            outputs.extend(self.contribution_event(&id, None, event, now));
        }
        for owner in 0..self.instances.len() {
            if self.instances[owner].state == LifecycleState::Running
                && self.registry.extensions()[owner]
                    .contributions
                    .iter()
                    .any(|entry| {
                        entry.kind == ContributionKind::EventHandler && entry.events.is_empty()
                    })
            {
                let output = self.instances[owner].runtime.on_event(event, now);
                outputs.push(self.track_output(owner, output));
            }
        }
        outputs
    }

    pub(super) fn contribution_event(
        &mut self,
        id: &ExtensionId,
        expected_generation: Option<u64>,
        event: &peninsula_contracts::Event,
        now: Instant,
    ) -> Option<ExtensionOutput> {
        let &owner = self.owners.get(id)?;
        let context = self.contributions.runs.get(id)?.context.clone();
        if expected_generation.is_some_and(|expected| expected != context.generation()) {
            return None;
        }
        let output = self.instances[owner]
            .runtime
            .on_contribution_event(&context, id, event, now);
        Some(self.track_scoped_output(owner, id, context.generation(), output))
    }

    pub fn on_action(
        &mut self,
        source_id: &ExtensionId,
        action: Action,
        now: Instant,
    ) -> Result<ExtensionOutput, String> {
        let owner = *self.owners.get(source_id).ok_or("unknown action source")?;
        if self.instances[owner].state != LifecycleState::Running {
            return Err("extension stopped".into());
        }
        if self.registry.get(source_id).is_some_and(|entry| {
            matches!(
                entry.kind,
                ContributionKind::Widget | ContributionKind::Capsule
            )
        }) && !self.contribution_running(source_id)
        {
            return Err("contribution stopped".into());
        }
        if let Some(run) = self.contributions.runs.get(source_id) {
            let context = run.context.clone();
            let output = self.instances[owner]
                .runtime
                .on_contribution_action(&context, source_id, action, now);
            return Ok(self.track_scoped_output(owner, source_id, context.generation(), output));
        }
        let output = self.instances[owner].runtime.on_action(action, now);
        Ok(self.track_output(owner, output))
    }

    pub fn drain_context_tasks(&mut self) -> ExtensionOutput {
        let (scheduled, mut canceled) = self.context.drain_tasks();
        for key in &canceled {
            if let Some(owner) = task_owner(key).and_then(|(id, _, _)| self.owners.get(&id)) {
                self.instances[*owner].owned_tasks.remove(key);
            }
        }
        let schedule = scheduled
            .into_iter()
            .filter_map(|(task_id, deadline)| {
                let (id, generation, _) = task_owner(&task_id)?;
                let owner = *self.owners.get(&id)?;
                let active = if self.registry.extensions()[owner].id == id {
                    self.instances[owner].generation == generation
                } else {
                    self.contributions
                        .runs
                        .get(&id)
                        .is_some_and(|run| run.context.generation() == generation)
                };
                if self.instances[owner].state == LifecycleState::Running && active {
                    self.instances[owner].owned_tasks.insert(task_id.clone());
                    Some(peninsula_contracts::ScheduledTask { task_id, deadline })
                } else {
                    canceled.push(task_id);
                    None
                }
            })
            .collect();
        ExtensionOutput {
            schedule,
            cancel_tasks: canceled,
            ..Default::default()
        }
    }
}

fn task_owner(key: &str) -> Option<(ExtensionId, u64, &str)> {
    let mut parts = key.splitn(3, "::");
    Some((
        ExtensionId::new(parts.next()?).ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?,
    ))
}
