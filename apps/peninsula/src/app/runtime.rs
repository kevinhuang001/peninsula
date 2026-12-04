use peninsula_contracts::ExtensionId;
use peninsula_core::{
    actions::ActionDispatcher, datasource::DataSourceManager, extensions::ExtensionManager,
    mascot::MascotHost, notifications::NotificationManager, Scheduler,
};
use peninsula_sdk::secrets::SecretStore;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub(super) struct ApplicationRuntime {
    pub(super) notifications: NotificationManager,
    pub(super) datasources: DataSourceManager,
    pub(super) secret_store: SecretStore,
    pub(super) scheduler: Scheduler,
    pub(super) action_dispatcher: ActionDispatcher,
    pub(super) extensions: ExtensionManager,
    pub(super) mascot: MascotHost,
    pub(super) sources: SourceSynchronization,
}

#[derive(Default)]
pub(super) struct SourceSynchronization {
    registered: Option<u64>,
    applied: Option<(u64, u64)>,
    retry_at: Option<Instant>,
}

impl SourceSynchronization {
    pub(super) fn sync(
        &mut self,
        sources: &mut DataSourceManager,
        extensions: &mut ExtensionManager,
        now: Instant,
    ) {
        let revision = sources.catalog_revision();
        let contribution_revision = extensions.contribution_revision();
        if self.registered == Some(revision)
            && self.applied == Some((revision, contribution_revision))
        {
            return;
        }
        let owner = ExtensionId::builtin(peninsula_core::datasource::CATALOG_OWNER);
        if self.registered != Some(revision) && self.retry_at.is_none_or(|deadline| now >= deadline)
        {
            match extensions.sync_external_contributions(&owner, sources.contributions()) {
                Ok(()) => {
                    self.registered = Some(revision);
                    self.retry_at = None;
                }
                Err(_) => self.retry_at = Some(now + Duration::from_secs(1)),
            }
        }
        let revision_pair = (revision, extensions.contribution_revision());
        if self.applied != Some(revision_pair) {
            let mut state = peninsula_core::datasource::ContributionStateSnapshot {
                owner_running: extensions.running(&owner),
                ..Default::default()
            };
            if let Some(descriptor) = extensions.registry().extension(&owner) {
                for entry in &descriptor.contributions {
                    if extensions.contribution_running(&entry.id) {
                        state.running.insert(entry.id.clone());
                    }
                    if let Some(values) = extensions.configured_contribution_settings(&entry.id) {
                        state.settings.insert(entry.id.clone(), values.clone());
                    }
                }
            }
            sources.apply_contribution_state(&state);
            self.applied = Some(revision_pair);
        }
    }

    pub(super) fn retry_at(&self) -> Option<Instant> {
        self.retry_at
    }
}

impl ApplicationRuntime {
    pub(super) fn sync_sources(&mut self, now: Instant) {
        self.sources
            .sync(&mut self.datasources, &mut self.extensions, now);
    }
}

pub(super) fn runtimes() -> Vec<Box<dyn peninsula_extension::RuntimeExtension>> {
    let mut runtimes = peninsula_builtins::runtimes();
    runtimes.push(Box::new(peninsula_core::datasource::DataSourceCatalog));
    runtimes
}

pub(super) fn registry() -> peninsula_core::extensions::registry::ExtensionRegistry {
    let mut registry = peninsula_core::extensions::registry::ExtensionRegistry::default();
    for runtime in runtimes() {
        registry
            .register(runtime.registration_descriptor())
            .expect("valid built-in contribution");
    }
    registry
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod tests;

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

pub(super) fn host_context() -> peninsula_sdk::HostContext {
    peninsula_sdk::HostContext::new(user_data_dir(), user_config_dir())
}
