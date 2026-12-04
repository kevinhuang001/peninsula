use crate::{
    auth::AuthTokens,
    cache::ExtensionCache,
    http::HttpClient,
    process::ProcessExecutor,
    secrets::SecretStore,
    settings::SettingsApi,
    storage::{extension_directory, ExtensionStorage},
    tasks::TaskScope,
};
use peninsula_contracts::{ExtensionId, Settings};
use std::{path::PathBuf, time::Duration};

/// A typed view of services for one in-process extension.
#[derive(Clone, Debug)]
pub struct SdkContext {
    extension: Option<ExtensionId>,
    data_dir: PathBuf,
    config_dir: PathBuf,
    tasks: TaskScope,
}

impl SdkContext {
    pub(crate) fn new(
        extension: Option<ExtensionId>,
        data_dir: PathBuf,
        config_dir: PathBuf,
        tasks: TaskScope,
    ) -> Self {
        Self {
            extension,
            data_dir,
            config_dir,
            tasks,
        }
    }

    pub fn extension_id(&self) -> Option<&ExtensionId> {
        self.extension.as_ref()
    }

    pub(crate) fn extension_data_dir(&self, id: &ExtensionId) -> PathBuf {
        extension_directory(&self.data_dir, id)
    }

    pub fn storage(&self) -> ExtensionStorage {
        let id = self
            .extension_id()
            .cloned()
            .unwrap_or_else(|| ExtensionId::builtin("core.host"));
        ExtensionStorage::new(&self.config_dir, &self.data_dir, &id)
    }

    pub fn secrets(&self) -> SecretStore {
        let path = self
            .extension_id()
            .map_or_else(|| self.data_dir.clone(), |id| self.extension_data_dir(id));
        SecretStore::new(path.join("secrets.json"), self.data_dir.clone())
    }

    pub fn auth(&self) -> AuthTokens {
        AuthTokens::new(self.secrets())
    }

    pub fn cache(&self) -> ExtensionCache {
        ExtensionCache::new(self.storage().cache().clone())
    }

    pub fn http_client(
        &self,
        connect_timeout: Duration,
        timeout: Duration,
        user_agent: &str,
    ) -> Result<HttpClient, reqwest::Error> {
        HttpClient::new(connect_timeout, timeout, user_agent)
    }

    pub fn settings(&self, values: &Settings) -> SettingsApi {
        SettingsApi::from_values(values.clone())
    }

    pub fn process(&self) -> ProcessExecutor {
        ProcessExecutor
    }

    pub fn tasks(&self) -> TaskScope {
        self.tasks.clone()
    }

    pub fn log(&self, level: crate::diagnostics::Level, message: &str) {
        crate::diagnostics::emit(self.extension_id(), level, message);
    }
}
