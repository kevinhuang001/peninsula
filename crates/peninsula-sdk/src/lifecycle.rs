use crate::{
    execution::tasks::{TaskRegistry, TaskScope},
    security::secrets::SecretStore,
    storage::{extension_directory, ExtensionStorage},
};
use peninsula_contracts::ExtensionId;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};

type TaskCommands = Arc<Mutex<HashMap<String, Option<Instant>>>>;

/// Services for the current extension or contribution.
#[derive(Clone, Debug)]
pub struct ExtensionContext {
    extension: Option<ExtensionId>,
    data_dir: PathBuf,
    config_dir: PathBuf,
    tasks: TaskScope,
    owner: Option<ExtensionId>,
    generation: u64,
    task_commands: TaskCommands,
}

impl ExtensionContext {
    fn task_key(&self, task: String) -> String {
        self.owner.as_ref().map_or_else(
            || task.clone(),
            |owner| format!("{owner}::{}::{task}", self.generation),
        )
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn storage(&self) -> ExtensionStorage {
        let id = self
            .extension
            .clone()
            .unwrap_or_else(|| ExtensionId::builtin("core.host"));
        ExtensionStorage::new(&self.config_dir, &self.data_dir, &id)
    }

    pub fn secrets(&self) -> SecretStore {
        let directory = self
            .extension
            .as_ref()
            .map_or_else(|| self.data_dir.clone(), |id| self.extension_data_dir(id));
        SecretStore::new(directory.join("secrets.json"), self.data_dir.clone())
    }

    pub fn tasks(&self) -> TaskScope {
        self.tasks.clone()
    }

    pub fn log(&self, level: crate::diagnostics::Level, message: &str) {
        crate::diagnostics::emit(self.extension.as_ref(), level, message);
    }

    pub fn schedule_at(&self, task_id: impl Into<String>, deadline: Instant) {
        if let Ok(mut commands) = self.task_commands.lock() {
            commands.insert(self.task_key(task_id.into()), Some(deadline));
        }
    }

    pub fn cancel_task(&self, task_id: impl Into<String>) {
        if let Ok(mut commands) = self.task_commands.lock() {
            commands.insert(self.task_key(task_id.into()), None);
        }
    }

    /// Existing native extensions use this layout for their persisted data.
    pub fn extension_data_dir(&self, id: &ExtensionId) -> PathBuf {
        extension_directory(&self.data_dir, id)
    }
}

/// Owns the host's task registries and creates scoped extension contexts.
#[derive(Clone, Debug)]
pub struct HostContext {
    data_dir: PathBuf,
    config_dir: PathBuf,
    task_commands: TaskCommands,
    task_scopes: TaskRegistry,
}

impl HostContext {
    pub fn new(data_dir: PathBuf, config_dir: PathBuf) -> Self {
        Self {
            data_dir,
            config_dir,
            task_commands: Default::default(),
            task_scopes: TaskRegistry::default(),
        }
    }

    pub fn unscoped(&self) -> ExtensionContext {
        self.context(None, None, 0, TaskScope::default())
    }

    pub fn scoped_at(&self, owner: &ExtensionId, generation: u64) -> ExtensionContext {
        self.scoped_contribution(owner, owner, generation)
    }

    pub fn scoped_contribution(
        &self,
        owner: &ExtensionId,
        contribution: &ExtensionId,
        generation: u64,
    ) -> ExtensionContext {
        self.context(
            Some(owner.clone()),
            Some(contribution.clone()),
            generation,
            self.task_scopes.scope(contribution, generation),
        )
    }

    fn context(
        &self,
        extension: Option<ExtensionId>,
        owner: Option<ExtensionId>,
        generation: u64,
        tasks: TaskScope,
    ) -> ExtensionContext {
        ExtensionContext {
            extension,
            data_dir: self.data_dir.clone(),
            config_dir: self.config_dir.clone(),
            tasks,
            owner,
            generation,
            task_commands: self.task_commands.clone(),
        }
    }

    pub fn shutdown_tasks(&self, context: &ExtensionContext) -> bool {
        context
            .owner
            .as_ref()
            .is_none_or(|owner| self.task_scopes.cancel(owner, context.generation))
    }

    pub fn reap_tasks(&self) {
        self.task_scopes.reap();
    }

    pub fn can_start_tasks(&self, id: &ExtensionId) -> bool {
        self.task_scopes.can_start(id)
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn drain_tasks(&self) -> (Vec<(String, Instant)>, Vec<String>) {
        let commands = self
            .task_commands
            .lock()
            .map(|mut commands| std::mem::take(&mut *commands))
            .unwrap_or_default();
        let mut scheduled = Vec::new();
        let mut canceled = Vec::new();
        for (key, deadline) in commands {
            match deadline {
                Some(deadline) => scheduled.push((key, deadline)),
                None => canceled.push(key),
            }
        }
        (scheduled, canceled)
    }
}
