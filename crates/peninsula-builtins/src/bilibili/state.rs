use peninsula_sdk::storage::StorageArea;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnreadIncrease {
    pub category: String,
    pub increase: u64,
}

#[derive(Default, Deserialize, Serialize)]
pub struct SyncState {
    counts: BTreeMap<String, u64>,
    initialized: bool,
}

impl SyncState {
    pub fn load_storage(
        storage: &StorageArea,
    ) -> Result<Self, peninsula_sdk::storage::StorageError> {
        Ok(storage.read_json("unread-counts.json")?.unwrap_or_default())
    }

    pub fn save_storage(
        &self,
        storage: &StorageArea,
    ) -> Result<(), peninsula_sdk::storage::StorageError> {
        storage.write_json("unread-counts.json", self)
    }

    /// Replaces the last known counts and returns only categories that grew.
    /// Decreases and unchanged snapshots are still retained and persisted.
    pub fn observe(&mut self, counts: BTreeMap<String, u64>) -> Vec<UnreadIncrease> {
        let increases = if self.initialized {
            counts
                .iter()
                .filter_map(|(category, count)| {
                    let previous = self.counts.get(category).copied().unwrap_or(0);
                    (*count > previous).then(|| UnreadIncrease {
                        category: category.clone(),
                        increase: *count - previous,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        self.counts = counts;
        self.initialized = true;
        increases
    }
}

#[cfg(test)]
mod tests;
