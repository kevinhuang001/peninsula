mod dispatch;

mod configuration;
mod contributions;
mod instance;
mod lifecycle;
mod lifecycle_records;
use instance::{ExtensionInstance, LifecycleState};
use lifecycle_records::LifecycleManager;
mod presentation;
mod prompts;
use prompts::PromptQueue;

use crate::{
    contracts::{
        Action, ContributionKind, ExtensionId, ExtensionOutput, Notification, NotificationAction,
        NotificationPresentation, Prompt, ReloadPolicy, SearchOption, Settings, WidgetView,
    },
    core::{contribution_catalog::ContributionCatalog, settings::SettingsStore, views::ViewCache},
    extension::{ExtensionRegistry, RuntimeExtension},
    sdk::{ExtensionContext, HostContext},
};
use std::{
    collections::{BTreeMap, HashMap},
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

pub struct SettingSearchResult {
    pub extension_id: ExtensionId,
    pub setting_key: String,
    pub query: String,
    pub result: Result<Vec<SearchOption>, String>,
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
    contribution_runs: HashMap<ExtensionId, ContributionRun>,
    contribution_failures: HashMap<ExtensionId, String>,
    contribution_generation: u64,
    visible: bool,
    motion_policy: crate::contracts::mascot::MotionPolicy,
    instances: Vec<ExtensionInstance>,
    lifecycle: LifecycleManager,
    context: HostContext,
    owners: HashMap<ExtensionId, usize>,
    settings: SettingsStore,
    effective_settings: HashMap<ExtensionId, Settings>,
    startup_output: Vec<ExtensionOutput>,
    widget_cache: ViewCache<ExtensionId, Option<Arc<WidgetView>>>,
    capsule_cache: ViewCache<usize, Vec<Arc<crate::contracts::CapsuleView>>>,
    setting_searches: HashMap<(ExtensionId, String), SettingSearchJob>,
    prompts: PromptQueue,
}

impl ExtensionManager {
    pub fn new(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        preferences: BTreeMap<ExtensionId, bool>,
    ) -> Self {
        let context = HostContext::new(user_data_dir(), user_config_dir());
        Self::initialize(extensions, context, Some(lifecycle_path()), preferences)
    }
    #[cfg(test)]
    fn with_context(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        context: HostContext,
        lifecycle_path: Option<PathBuf>,
    ) -> Self {
        Self::initialize(extensions, context, lifecycle_path, BTreeMap::new())
    }

    fn initialize(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        context: HostContext,
        lifecycle_path: Option<PathBuf>,
        contribution_preferences: BTreeMap<ExtensionId, bool>,
    ) -> Self {
        let mut registry = ExtensionRegistry::default();
        let instances = extensions
            .into_iter()
            .map(|runtime| {
                let descriptor = runtime.registration_descriptor();
                let id = descriptor.id.clone();
                registry
                    .register(descriptor)
                    .expect("valid extension descriptor");
                ExtensionInstance::new(id, runtime)
            })
            .collect();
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
            contribution_runs: HashMap::new(),
            contribution_failures: HashMap::new(),
            contribution_generation: 0,
            visible: true,
            motion_policy: Default::default(),
            instances,
            lifecycle: LifecycleManager::load(lifecycle_path),
            settings: SettingsStore::open(context.config_dir().join("extension-settings.json")),
            context,
            owners: HashMap::new(),
            effective_settings: HashMap::new(),
            startup_output: vec![],
            widget_cache: ViewCache::default(),
            capsule_cache: ViewCache::default(),
            setting_searches: HashMap::new(),
            prompts: PromptQueue::default(),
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
        for index in 0..host.instances.len() {
            host.load_contribution_settings(index);
        }
        host.start_enabled_extensions();
        host
    }

    pub fn registry(&self) -> &ExtensionRegistry {
        &self.registry
    }

    pub fn active_prompt(&mut self, now: Instant, visible: bool) -> Option<Prompt> {
        self.prompts.update(now, visible, |prompt| {
            self.owners
                .get(&prompt.source_extension_id)
                .is_some_and(|&owner| self.instances[owner].state == LifecycleState::Running)
                && self
                    .registry
                    .get(&prompt.contribution_id)
                    .is_some_and(|contribution| contribution.kind == ContributionKind::Prompt)
                && self
                    .registry
                    .owner(&prompt.contribution_id)
                    .is_some_and(|owner| owner.id == prompt.source_extension_id)
        })
    }

    pub fn invalidate_views(&mut self, id: &ExtensionId) {
        self.widget_cache.invalidate(id);
        if let Some(owner) = self.owners.get(id) {
            self.capsule_cache.invalidate(owner);
        }
    }

    pub fn mascot_sources(&self) -> Vec<crate::core::mascot::MascotSource> {
        self.instances
            .iter()
            .filter(|instance| instance.state == LifecycleState::Running)
            .filter_map(|instance| {
                let expressions = instance.runtime.mascot_expressions();
                (!expressions.is_empty()).then(|| {
                    (
                        instance.id.clone(),
                        expressions,
                        instance.runtime.mascot_state(),
                    )
                })
            })
            .collect()
    }
    pub fn data_dir(&self) -> &std::path::Path {
        self.context.data_dir()
    }

    pub fn on_notifications_committed(&mut self, notifications: &[Notification]) {
        for instance in &mut self.instances {
            if instance.state == LifecycleState::Running {
                instance.runtime.on_notifications_committed(notifications);
            }
        }
    }

    pub fn notification_presentation(
        &self,
        notification: &Notification,
    ) -> NotificationPresentation {
        self.instances
            .iter()
            .filter(|instance| instance.state == LifecycleState::Running)
            .map(|instance| &instance.runtime)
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
            .instances
            .iter()
            .enumerate()
            .filter(|(_, instance)| instance.state == LifecycleState::Running)
            .find_map(|(owner, instance)| {
                (self.registry.get(&notification.source_id).is_some()
                    && instance
                        .runtime
                        .handles_notification(&notification.source_id))
                .then_some(owner)
            })
        else {
            return Err(format!(
                "no notification extension registered for {}",
                notification.source_id
            ));
        };
        let result = self.instances[owner]
            .runtime
            .on_notification_action(notification, action);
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
        for owner in 0..self.instances.len() {
            if self.instances[owner].state != LifecycleState::Running {
                continue;
            }
            self.instances[owner].state = LifecycleState::Stopping;
            self.reconcile_contributions(owner);
            let instance = &mut self.instances[owner];
            let id = &instance.id;
            let context = self.context.scoped_at(id, instance.generation);
            context.sdk().tasks().cancel();
            if let Err(error) = instance.runtime.on_stop(&context) {
                crate::sdk::diagnostics::emit(
                    Some(id),
                    crate::sdk::diagnostics::Level::Error,
                    &format!("Extension on_stop failed: {error}"),
                );
            }
            if !self.context.shutdown_tasks(&context) {
                crate::sdk::diagnostics::emit(
                    Some(id),
                    crate::sdk::diagnostics::Level::Error,
                    "Extension tasks exceeded the shutdown deadline",
                );
            }
        }
    }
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
