use super::model::{Download, DownloadState};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Tracker {
    sources: HashMap<String, HashMap<String, DownloadState>>,
    notified: HashSet<String>,
}

impl Tracker {
    pub fn update(&mut self, source: &str, items: &[Download]) -> Vec<Download> {
        let Some(previous) = self.sources.get(source) else {
            self.sources.insert(
                source.to_owned(),
                items
                    .iter()
                    .map(|item| (item.id.clone(), item.state))
                    .collect(),
            );
            return Vec::new();
        };
        let completed = items
            .iter()
            .filter(|item| {
                item.state == DownloadState::Complete
                    && previous.get(&item.id) != Some(&DownloadState::Complete)
                    && !self.notified.contains(&item.id)
                    && item.path.is_file()
            })
            .cloned()
            .collect::<Vec<_>>();
        self.notified
            .extend(completed.iter().map(|item| item.id.clone()));
        self.sources.insert(
            source.to_owned(),
            items
                .iter()
                .map(|item| {
                    let state = if item.state == DownloadState::Complete && !item.path.is_file() {
                        DownloadState::Active
                    } else {
                        item.state
                    };
                    (item.id.clone(), state)
                })
                .collect(),
        );
        completed
    }
}

#[cfg(test)]
mod tests;
