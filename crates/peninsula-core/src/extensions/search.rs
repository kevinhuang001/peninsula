use super::{ExtensionManager, LifecycleState};
use peninsula_contracts::{ExtensionId, SearchOption};
use peninsula_extension::SettingSearchTask;
use peninsula_sdk::tasks::{CancellationToken, TaskScope};
use std::{
    collections::HashMap,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::mpsc,
};

pub struct SettingSearchResult {
    pub extension_id: ExtensionId,
    pub setting_key: String,
    pub query: String,
    pub result: Result<Vec<SearchOption>, String>,
}

struct Job {
    cancellation: CancellationToken,
    query: String,
    receiver: mpsc::Receiver<Result<Vec<SearchOption>, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

#[derive(Default)]
pub(super) struct SettingSearches {
    jobs: HashMap<(ExtensionId, String), Job>,
}

impl SettingSearches {
    fn start(
        &mut self,
        key: (ExtensionId, String),
        query: String,
        scope: TaskScope,
        task: SettingSearchTask,
        wake: impl FnOnce() + Send + 'static,
    ) -> Result<(), String> {
        self.jobs.remove(&key);
        let cancellation = CancellationToken::default();
        let cancel = cancellation.clone();
        let (sender, receiver) = mpsc::channel();
        scope
            .spawn(format!("settings-search-{}", key.0), move |scope_cancel| {
                if !scope_cancel.is_cancelled() {
                    let result = catch_unwind(AssertUnwindSafe(|| task(cancel)))
                        .unwrap_or_else(|_| Err("搜索任务意外结束".into()));
                    let _ = sender.send(result);
                }
                drop(sender);
                wake();
            })
            .map_err(|error| format!("unable to start setting search: {error}"))?;
        self.jobs.insert(
            key,
            Job {
                cancellation,
                query,
                receiver,
            },
        );
        Ok(())
    }

    pub(super) fn cancel_owner(&mut self, owner: &ExtensionId) {
        self.jobs.retain(|(id, _), _| id != owner);
    }

    pub(super) fn clear(&mut self) {
        self.jobs.clear();
    }

    fn drain(&mut self) -> Vec<SettingSearchResult> {
        let mut finished = Vec::new();
        self.jobs.retain(|(id, key), job| {
            let result = match job.receiver.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Disconnected) => Err("搜索任务意外结束".into()),
                Err(mpsc::TryRecvError::Empty) => return true,
            };
            finished.push(SettingSearchResult {
                extension_id: id.clone(),
                setting_key: key.clone(),
                query: std::mem::take(&mut job.query),
                result,
            });
            false
        });
        finished
    }
}

impl ExtensionManager {
    pub fn search_setting(
        &mut self,
        id: &ExtensionId,
        setting_key: &str,
        query: &str,
        wake: impl FnOnce() + Send + 'static,
    ) -> Result<(), String> {
        let (Some(&owner), Some(descriptor)) = (self.owners.get(id), self.registry.extension(id))
        else {
            return Err(format!("settings owner {id} is not registered"));
        };
        let field = descriptor
            .settings
            .iter()
            .find(|field| field.key == setting_key)
            .ok_or_else(|| format!("unknown search setting {setting_key}"))?;
        let search = field
            .search
            .as_ref()
            .ok_or_else(|| format!("setting {setting_key} does not declare search"))?;
        let key = (id.clone(), setting_key.to_owned());
        if query.trim().chars().count() < search.min_query_chars {
            self.setting_searches.jobs.remove(&key);
            return Ok(());
        }
        let task = self.instances[owner]
            .runtime
            .setting_search(&search.provider, query.trim())
            .ok_or_else(|| format!("search provider {} is unavailable", search.provider))?;
        if self.instances[owner].state != LifecycleState::Running {
            return Err("扩展已停用".into());
        }
        let scope = self
            .context
            .scoped_at(id, self.instances[owner].generation)
            .sdk()
            .tasks();
        self.setting_searches
            .start(key, query.to_owned(), scope, task, wake)
    }

    pub fn take_setting_search_results(&mut self) -> Vec<SettingSearchResult> {
        self.setting_searches.drain()
    }
}

#[cfg(test)]
mod tests;
