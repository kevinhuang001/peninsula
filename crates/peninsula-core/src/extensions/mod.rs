mod contribution_catalog;
mod dispatch;
pub mod registry;

mod configuration;
pub use crate::settings::SettingsWriteError;
use configuration::ExtensionConfiguration;
pub use configuration::SettingsUpdate;
mod contributions;
use contributions::ContributionRuntime;
mod instance;
mod lifecycle;
mod lifecycle_records;
use instance::{ExtensionInstance, LifecycleState};
use lifecycle_records::LifecycleManager;
mod presentation;
use presentation::PresentationCache;
mod prompts;
mod search;
use prompts::PromptQueue;
pub use search::SettingSearchResult;
use search::SettingSearches;

use crate::{settings::SettingsStore, views::ViewCache};
use contribution_catalog::ContributionCatalog;
use peninsula_contracts::{
    Action, ContributionKind, ExtensionId, ExtensionOutput, Notification, NotificationAction,
    NotificationPresentation, Prompt, ReloadPolicy, Settings, WidgetView,
};
use peninsula_extension::RuntimeExtension;
use peninsula_sdk::{ExtensionContext, HostContext};
use registry::ExtensionRegistry;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

pub struct ExtensionManager {
    registry: ExtensionRegistry,
    presentation: PresentationCache,
    contributions: ContributionRuntime,
    configuration: ExtensionConfiguration,
    registry_revision: u64,
    contribution_revision: u64,
    visible: bool,
    motion_policy: peninsula_contracts::mascot::MotionPolicy,
    instances: Vec<ExtensionInstance>,
    lifecycle: LifecycleManager,
    context: HostContext,
    owners: HashMap<ExtensionId, usize>,
    startup_output: Vec<ExtensionOutput>,
    setting_searches: SettingSearches,
    prompts: PromptQueue,
}

impl ExtensionManager {
    #[cfg(test)]
    fn with_context(
        extensions: Vec<Box<dyn RuntimeExtension>>,
        context: HostContext,
        lifecycle_path: Option<PathBuf>,
    ) -> Self {
        Self::open(extensions, context, lifecycle_path, BTreeMap::new())
    }

    pub fn open(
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
            configuration: ExtensionConfiguration::open(context.config_dir()),
            contributions: ContributionRuntime::new(catalog, contribution_preferences),
            presentation: PresentationCache::default(),
            registry,
            registry_revision: 0,
            contribution_revision: 0,
            visible: true,
            motion_policy: Default::default(),
            instances,
            lifecycle: LifecycleManager::load(lifecycle_path),
            context,
            owners: HashMap::new(),
            startup_output: vec![],
            setting_searches: SettingSearches::default(),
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
            match host.configuration.extensions.load(descriptor) {
                Ok(settings) => {
                    host.configuration
                        .effective
                        .insert(descriptor.id.clone(), settings);
                }
                Err(error) => {
                    host.configuration
                        .errors
                        .insert(descriptor.id.clone(), error);
                }
            }
        }
        for index in 0..host.instances.len() {
            host.load_contribution_settings(index);
        }
        host.start_enabled_extensions();
        host
    }

    pub fn registry_revision(&self) -> u64 {
        self.registry_revision
    }

    pub fn contribution_revision(&self) -> u64 {
        self.contribution_revision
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
        self.presentation.widgets.invalidate(id);
        if let Some(owner) = self.owners.get(id) {
            self.presentation.capsules.invalidate(owner);
        }
    }

    pub fn mascot_sources(&self) -> Vec<crate::mascot::MascotSource> {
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
            self.presentation.widgets.invalidate(&contribution.id);
        }
        self.presentation.capsules.invalidate(&owner);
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
            context.tasks().cancel();
            if let Err(error) = instance.runtime.on_stop(&context) {
                peninsula_sdk::diagnostics::emit(
                    Some(id),
                    peninsula_sdk::diagnostics::Level::Error,
                    &format!("Extension on_stop failed: {error}"),
                );
            }
            if !self.context.shutdown_tasks(&context) {
                peninsula_sdk::diagnostics::emit(
                    Some(id),
                    peninsula_sdk::diagnostics::Level::Error,
                    "Extension tasks exceeded the shutdown deadline",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
