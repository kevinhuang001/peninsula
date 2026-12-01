mod configuration;
mod contributions;
mod lifecycle;
mod presentation;

use crate::{
    core::{contribution_catalog::ContributionCatalog, settings::SettingsStore, views::ViewCache},
    extension::{
        Action, ContributionKind, ExtensionContext, ExtensionId,
        ExtensionOutput, ExtensionRegistry, LifecycleManager,
        Notification, NotificationAction, NotificationPresentation, Prompt, ReloadPolicy,
        RuntimeExtension, SearchOption, Settings, WidgetView,
    },
};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::PathBuf,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

struct SettingSearchJob {
    cancellation: crate::sdk::tasks::CancellationToken,
    query: String,
    receiver: mpsc::Receiver<Result<Vec<SearchOption>, String>>,
}

impl Drop for SettingSearchJob {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

struct ActivePrompt {
    prompt: Prompt,
    remaining: Duration,
    deadline: Option<Instant>,
}

pub struct SettingSearchResult {
    pub extension_id: ExtensionId,
    pub setting_key: String,
    pub query: String,
    pub result: Result<Vec<SearchOption>, String>,
}
/// All feature implementations are registered through this host collection.
/// It routes by extension IDs and keeps feature logic out of App and Capsule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleState {
    Registered,
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
}
struct ContributionRun {
    context: ExtensionContext,
    last_update: Option<Instant>,
}

pub struct ExtensionManager {
    registry: ExtensionRegistry,
    catalog: ContributionCatalog,
    registration_errors: HashMap<ExtensionId, String>,
    settings_errors: HashMap<ExtensionId, String>,
    contribution_settings: SettingsStore,
    contribution_preferences: BTreeMap<ExtensionId, bool>,
    active_contributions: Vec<BTreeMap<ExtensionId, Settings>>,
    contribution_runs: HashMap<ExtensionId, ContributionRun>,
    contribution_failures: HashMap<ExtensionId, String>,
    contribution_generation: u64,
    states: Vec<LifecycleState>,
    generations: Vec<u64>,
    last_updates: Vec<Option<Instant>>,
    owned_tasks: Vec<std::collections::HashSet<String>>,
    visible: bool,
    motion_policy: crate::core::mascot::MotionPolicy,
    extensions: Vec<Box<dyn RuntimeExtension>>,
    lifecycle: LifecycleManager,
    context: ExtensionContext,
    owners: HashMap<ExtensionId, usize>,
    settings: SettingsStore,
    effective_settings: HashMap<ExtensionId, Settings>,
    startup_output: Vec<ExtensionOutput>,
    widget_cache: ViewCache<ExtensionId, Option<Arc<WidgetView>>>,
    capsule_cache: ViewCache<usize, Vec<Arc<crate::extension::CapsuleView>>>,
    setting_searches: HashMap<(ExtensionId, String), SettingSearchJob>,
    prompt_queue: VecDeque<Prompt>,
    active_prompt: Option<ActivePrompt>,
    prompt_visible: bool,
}

impl ExtensionManager {
    pub fn new(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        preferences: BTreeMap<ExtensionId, bool>,
    ) -> Self {
        let context = ExtensionContext::new(user_data_dir(), user_config_dir());
        Self::initialize(extensions, context, Some(lifecycle_path()), preferences)
    }
    #[cfg(test)]
    fn with_context(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        context: ExtensionContext,
        lifecycle_path: Option<PathBuf>,
    ) -> Self {
        Self::initialize(extensions, context, lifecycle_path, BTreeMap::new())
    }

    fn initialize(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        context: ExtensionContext,
        lifecycle_path: Option<PathBuf>,
        contribution_preferences: BTreeMap<ExtensionId, bool>,
    ) -> Self {
        let mut registry = ExtensionRegistry::default();
        for runtime in &extensions {
            registry
                .register(runtime.registration_descriptor())
                .expect("valid extension descriptor");
        }
        let catalog_path = lifecycle_path
            .as_ref()
            .map(|_| context.config_dir().join("contribution-catalog.json"));
        let catalog = ContributionCatalog::load(catalog_path, &mut registry);
        let mut host = Self {
            registry,
            catalog,
            registration_errors: HashMap::new(),
            settings_errors: HashMap::new(),
            contribution_settings: SettingsStore::open(
                context.config_dir().join("contribution-settings.json"),
            ),
            contribution_preferences,
            active_contributions: vec![BTreeMap::new(); extensions.len()],
            contribution_runs: HashMap::new(),
            contribution_failures: HashMap::new(),
            contribution_generation: 0,
            states: vec![LifecycleState::Registered; extensions.len()],
            generations: vec![0; extensions.len()],
            last_updates: vec![None; extensions.len()],
            owned_tasks: vec![Default::default(); extensions.len()],
            visible: true,
            motion_policy: Default::default(),
            extensions,
            lifecycle: LifecycleManager::load(lifecycle_path),
            settings: SettingsStore::open(context.config_dir().join("extension-settings.json")),
            context,
            owners: HashMap::new(),
            effective_settings: HashMap::new(),
            startup_output: vec![],
            widget_cache: ViewCache::default(),
            capsule_cache: ViewCache::default(),
            setting_searches: HashMap::new(),
            prompt_queue: VecDeque::new(),
            active_prompt: None,
            prompt_visible: false,
        };
        for (index, descriptor) in host.registry.extensions().iter().enumerate() {
            for entry in &descriptor.contributions {
                host.owners.insert(entry.id.clone(), index);
            }
            host.owners.insert(descriptor.id.clone(), index);
            if descriptor.settings.is_empty() {
                continue;
            }
            match host.settings.load(descriptor) {
                Ok(settings) => {
                    host.effective_settings
                        .insert(descriptor.id.clone(), settings);
                }
                Err(error) => {
                    host.settings_errors.insert(descriptor.id.clone(), error);
                }
            }
        }
        for index in 0..host.extensions.len() {
            host.load_contribution_settings(index);
        }
        host.start_enabled_extensions();
        host
    }

    pub fn registry(&self) -> &ExtensionRegistry {
        &self.registry
    }

    pub fn active_prompt(&mut self, now: Instant, visible: bool) -> Option<Prompt> {
        self.prompt_visible = visible;
        let expired = self
            .active_prompt
            .as_ref()
            .and_then(|active| active.deadline)
            .is_some_and(|deadline| now >= deadline);
        if expired {
            self.active_prompt = None;
        } else if let Some(active) = &mut self.active_prompt {
            if let Some(deadline) = active.deadline.filter(|_| !visible) {
                active.remaining = deadline.saturating_duration_since(now);
                active.deadline = None;
            } else if active.deadline.is_none() && visible {
                active.deadline = Some(now + active.remaining);
            }
        }
        while self.active_prompt.is_none() && visible {
            let prompt = self.prompt_queue.pop_front()?;
            let valid = self
                .owners
                .get(&prompt.source_extension_id)
                .is_some_and(|owner| self.states[*owner] == LifecycleState::Running)
                && self
                    .registry
                    .get(&prompt.contribution_id)
                    .is_some_and(|contribution| contribution.kind == ContributionKind::Prompt)
                && self
                    .registry
                    .owner(&prompt.contribution_id)
                    .is_some_and(|owner| owner.id == prompt.source_extension_id);
            if valid {
                let duration = prompt.duration.max(Duration::from_millis(250));
                self.active_prompt = Some(ActivePrompt {
                    prompt,
                    remaining: duration,
                    deadline: Some(now + duration),
                });
            }
        }
        self.active_prompt
            .as_ref()
            .map(|active| active.prompt.clone())
    }
    pub fn invalidate_views(&mut self, id: &ExtensionId) {
        self.widget_cache.invalidate(id);
        if let Some(owner) = self.owners.get(id) {
            self.capsule_cache.invalidate(owner);
        }
    }

    pub fn mascot_sources(&self) -> Vec<crate::core::mascot::MascotSource> {
        self.extensions
            .iter()
            .enumerate()
            .filter(|(i, _)| self.states[*i] == LifecycleState::Running)
            .filter_map(|(owner, e)| {
                let expressions = e.mascot_expressions();
                (!expressions.is_empty()).then(|| {
                    (
                        self.registry.extensions()[owner].id.clone(),
                        expressions,
                        e.mascot_state(),
                    )
                })
            })
            .collect()
    }
    pub fn data_dir(&self) -> &std::path::Path {
        self.context.data_dir()
    }
    pub fn next_wake(
        &self,
        now: Instant,
        capsule_visible: bool,
        active_widget: Option<&ExtensionId>,
    ) -> Option<Instant> {
        let mut wake = active_widget.and_then(|id| self.widget_cache.refresh_at(id));
        wake = wake
            .into_iter()
            .chain(
                self.active_prompt
                    .as_ref()
                    .and_then(|active| active.deadline),
            )
            .chain(
                (self.prompt_visible
                    && self.active_prompt.is_none()
                    && !self.prompt_queue.is_empty())
                .then_some(now),
            )
            .chain((!self.setting_searches.is_empty()).then_some(now + Duration::from_millis(100)))
            .min();
        for owner in 0..self.extensions.len() {
            if self.states[owner] != LifecycleState::Running {
                continue;
            }
            let due = match self.registry.extensions()[owner].execution_policy {
                crate::extension::ExecutionPolicy::Interval(interval) => {
                    Some(self.last_updates[owner].unwrap_or(now) + interval)
                }
                crate::extension::ExecutionPolicy::WhenVisible if self.visible => {
                    Some(now + Duration::from_secs(1))
                }
                _ => None,
            };
            wake = wake.into_iter().chain(due).min();
            if capsule_visible {
                wake = wake
                    .into_iter()
                    .chain(self.capsule_cache.refresh_at(&owner))
                    .min();
            }
        }
        for (id, run) in &self.contribution_runs {
            use crate::extension::ExecutionPolicy::*;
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
    fn track_output(&mut self, owner: usize, output: ExtensionOutput) -> ExtensionOutput {
        let id = self.registry.extensions()[owner].id.clone();
        self.track_scoped_output(owner, &id, self.generations[owner], output)
    }

    fn track_scoped_output(
        &mut self,
        owner: usize,
        source: &ExtensionId,
        generation: u64,
        mut output: ExtensionOutput,
    ) -> ExtensionOutput {
        let id = self.registry.extensions()[owner].id.clone();
        if self.states[owner] == LifecycleState::Running {
            self.sync_dynamic_contributions(owner);
            self.reconcile_contributions(owner);
        }
        if source != &id
            && !self
                .contribution_runs
                .get(source)
                .is_some_and(|run| run.context.generation() == generation)
        {
            return ExtensionOutput::default();
        }
        for task in &mut output.schedule {
            task.task_id = format!("{source}::{generation}::{}", task.task_id);
            self.owned_tasks[owner].insert(task.task_id.clone());
        }
        for task in &mut output.cancel_tasks {
            *task = format!("{source}::{generation}::{task}");
            self.owned_tasks[owner].remove(task);
        }
        output.notifications.retain(|n| {
            self.accepts_notification(&n.source_id)
                && self
                    .registry
                    .owner(&n.source_id)
                    .is_some_and(|d| d.id == id)
                && self.extensions[owner].handles_notification(&n.source_id)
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
            self.prompt_queue.push_back(prompt);
        }
        output
    }
    pub fn update(&mut self, now: Instant) -> Vec<ExtensionOutput> {
        self.context.reap_tasks();
        let mut outputs = std::mem::take(&mut self.startup_output);
        for owner in 0..self.extensions.len() {
            if self.states[owner] != LifecycleState::Running {
                continue;
            }
            let due = match self.registry.extensions()[owner].execution_policy {
                crate::extension::ExecutionPolicy::EventDriven => false,
                crate::extension::ExecutionPolicy::WhenVisible => self.visible,
                crate::extension::ExecutionPolicy::OnEnable => self.last_updates[owner].is_none(),
                crate::extension::ExecutionPolicy::Interval(d) => self.last_updates[owner]
                    .is_none_or(|last| now.saturating_duration_since(last) >= d),
            };
            if due {
                let output = self.extensions[owner].update(now);
                self.last_updates[owner] = Some(now);
                outputs.push(self.track_output(owner, output));
            }
        }
        let due: Vec<_> = self
            .contribution_runs
            .iter_mut()
            .filter_map(|(id, run)| {
                use crate::extension::ExecutionPolicy::*;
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
                .contribution_runs
                .get(&id)
                .is_some_and(|run| run.context.generation() == context.generation())
            {
                let output = self.extensions[owner].on_contribution_update(&context, &id, now);
                outputs.push(self.track_scoped_output(owner, &id, context.generation(), output));
            }
        }
        outputs
    }
    pub fn on_event(
        &mut self,
        event: &crate::extension::Event,
        now: Instant,
    ) -> Vec<ExtensionOutput> {
        use crate::extension::Event;
        if let Event::Custom(task) = event {
            if let Some((id, generation, local)) = task_owner(task) {
                let Some(&owner) = self.owners.get(&id) else {
                    return Vec::new();
                };
                if self.states[owner] != LifecycleState::Running
                    || !self.owned_tasks[owner].remove(task)
                {
                    return Vec::new();
                }
                let local = Event::Custom(local.into());
                if self.registry.extensions()[owner].id == id
                    && self.generations[owner] == generation
                {
                    let output = self.extensions[owner].on_event(&local, now);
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
            .contribution_runs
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
        for owner in 0..self.extensions.len() {
            if self.states[owner] == LifecycleState::Running
                && self.registry.extensions()[owner]
                    .contributions
                    .iter()
                    .any(|entry| {
                        entry.kind == ContributionKind::EventHandler && entry.events.is_empty()
                    })
            {
                let output = self.extensions[owner].on_event(event, now);
                outputs.push(self.track_output(owner, output));
            }
        }
        outputs
    }

    fn contribution_event(
        &mut self,
        id: &ExtensionId,
        expected_generation: Option<u64>,
        event: &crate::extension::Event,
        now: Instant,
    ) -> Option<ExtensionOutput> {
        let &owner = self.owners.get(id)?;
        let context = self.contribution_runs.get(id)?.context.clone();
        if expected_generation.is_some_and(|expected| expected != context.generation()) {
            return None;
        }
        let output = self.extensions[owner].on_contribution_event(&context, id, event, now);
        Some(self.track_scoped_output(owner, id, context.generation(), output))
    }

    pub fn on_action(
        &mut self,
        source_id: &ExtensionId,
        action: Action,
        now: Instant,
    ) -> Result<ExtensionOutput, String> {
        let owner = *self.owners.get(source_id).ok_or("unknown action source")?;
        if self.states[owner] != LifecycleState::Running {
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
        if let Some(run) = self.contribution_runs.get(source_id) {
            let context = run.context.clone();
            let output =
                self.extensions[owner].on_contribution_action(&context, source_id, action, now);
            return Ok(self.track_scoped_output(owner, source_id, context.generation(), output));
        }
        let output = self.extensions[owner].on_action(action, now);
        Ok(self.track_output(owner, output))
    }

    pub fn drain_context_tasks(&mut self) -> ExtensionOutput {
        let (scheduled, mut canceled) = self.context.drain_tasks();
        for key in &canceled {
            if let Some(owner) = task_owner(key).and_then(|(id, _, _)| self.owners.get(&id)) {
                self.owned_tasks[*owner].remove(key);
            }
        }
        let schedule = scheduled
            .into_iter()
            .filter_map(|(task_id, deadline)| {
                let (id, generation, _) = task_owner(&task_id)?;
                let owner = *self.owners.get(&id)?;
                let active = if self.registry.extensions()[owner].id == id {
                    self.generations[owner] == generation
                } else {
                    self.contribution_runs
                        .get(&id)
                        .is_some_and(|run| run.context.generation() == generation)
                };
                if self.states[owner] == LifecycleState::Running && active {
                    self.owned_tasks[owner].insert(task_id.clone());
                    Some(crate::extension::ScheduledTask { task_id, deadline })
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

    pub fn on_notifications_committed(&mut self, notifications: &[Notification]) {
        for (i, extension) in self.extensions.iter_mut().enumerate() {
            if self.states[i] != LifecycleState::Running {
                continue;
            }
            extension.on_notifications_committed(notifications);
        }
    }

    pub fn notification_presentation(
        &self,
        notification: &Notification,
    ) -> NotificationPresentation {
        self.extensions
            .iter()
            .enumerate()
            .filter(|(i, _)| self.states[*i] == LifecycleState::Running)
            .map(|(_, e)| e)
            .find(|extension| extension.handles_notification(&notification.source_id))
            .map_or_else(
                || NotificationPresentation::from_notification(notification),
                |extension| NotificationPresentation {
                    alert: extension.alert_view(notification),
                    center_item: extension.center_item_view(notification),
                },
            )
    }

    pub fn on_notification_action(
        &mut self,
        notification: &Notification,
        action: &NotificationAction,
    ) -> Result<(), String> {
        let Some(owner) = self
            .extensions
            .iter()
            .enumerate()
            .filter(|(i, _)| self.states[*i] == LifecycleState::Running)
            .find_map(|(owner, extension)| {
                (self.registry.get(&notification.source_id).is_some()
                    && extension.handles_notification(&notification.source_id))
                .then_some(owner)
            })
        else {
            return Err(format!(
                "no notification extension registered for {}",
                notification.source_id
            ));
        };
        let result = self.extensions[owner].on_notification_action(notification, action);
        for contribution in &self.registry.extensions()[owner].contributions {
            self.widget_cache.invalidate(&contribution.id);
        }
        self.capsule_cache.invalidate(&owner);
        result
    }
}

impl Drop for ExtensionManager {
    fn drop(&mut self) {
        self.setting_searches.clear();
        for owner in 0..self.extensions.len() {
            if self.states[owner] != LifecycleState::Running {
                continue;
            }
            self.states[owner] = LifecycleState::Stopping;
            self.reconcile_contributions(owner);
            let id = &self.registry.extensions()[owner].id;
            let context = self.context.scoped_at(id, self.generations[owner]);
            context.tasks().cancel();
            if let Err(error) = self.extensions[owner].on_stop(&context) {
                context.log(id, &format!("Extension on_stop failed: {error}"));
            }
            if !context.shutdown_tasks() {
                context.log(id, "Extension tasks exceeded the shutdown deadline");
            }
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

fn user_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("IslandLab");
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Library/Application Support/island-lab");
    }
    #[cfg(target_os = "linux")]
    {
        return std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(std::env::temp_dir)
                    .join(".local/share")
            })
            .join("island-lab");
    }
    #[allow(unreachable_code)]
    std::env::temp_dir().join("island-lab")
}

fn user_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("IslandLab");
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Library/Application Support/island-lab");
    }
    #[cfg(target_os = "linux")]
    {
        return std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(std::env::temp_dir)
                    .join(".config")
            })
            .join("island-lab");
    }
    #[allow(unreachable_code)]
    std::env::temp_dir().join("island-lab")
}

fn lifecycle_path() -> PathBuf {
    user_data_dir().join("extension-lifecycle.tsv")
}

#[cfg(test)]
mod tests;
