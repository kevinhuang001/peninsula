use crate::{
    core::{
        actions::ActionDispatcher, datasource::DataSourceManager,
        extension_manager::ExtensionManager, mascot::MascotHost,
        notifications::NotificationManager, Scheduler,
    },
    sdk::secrets::SecretStore,
};
use std::path::PathBuf;

pub(super) struct ApplicationRuntime {
    pub(super) notifications: NotificationManager,
    pub(super) datasources: DataSourceManager,
    pub(super) secret_store: SecretStore,
    pub(super) scheduler: Scheduler,
    pub(super) action_dispatcher: ActionDispatcher,
    pub(super) extensions: ExtensionManager,
    pub(super) mascot: MascotHost,
}

pub(super) fn runtimes() -> Vec<Box<dyn crate::extension::RuntimeExtension>> {
    let mut runtimes = crate::builtins::runtimes();
    runtimes.push(Box::new(crate::core::datasource::DataSourceCatalog));
    runtimes
}

pub(super) fn registry() -> crate::core::registry::ExtensionRegistry {
    let mut registry = crate::core::registry::ExtensionRegistry::default();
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

pub(super) fn host_context() -> crate::sdk::HostContext {
    crate::sdk::HostContext::new(user_data_dir(), user_config_dir())
}
