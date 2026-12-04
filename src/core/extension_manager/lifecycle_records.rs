use crate::contracts::ExtensionId;
use std::{collections::HashMap, fs, io, path::PathBuf};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ExtensionLifecycleRecord {
    pub version: String,
    pub enabled: bool,
    pub initialized: bool,
    pub last_result: String,
    pub last_failure: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct LifecycleManager {
    path: Option<PathBuf>,
    records: HashMap<ExtensionId, ExtensionLifecycleRecord>,
}

impl LifecycleManager {
    pub fn load(path: Option<PathBuf>) -> Self {
        let records = path
            .as_deref()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|contents| parse_records(&contents))
            .unwrap_or_default();
        Self { path, records }
    }

    pub fn record(&self, id: &ExtensionId) -> Option<&ExtensionLifecycleRecord> {
        self.records.get(id)
    }

    pub fn set(&mut self, id: ExtensionId, record: ExtensionLifecycleRecord) -> io::Result<()> {
        self.records.insert(id, record);
        self.save()
    }

    pub fn remove(&mut self, id: &ExtensionId) -> io::Result<()> {
        self.records.remove(id);
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut rows: Vec<_> = self.records.iter().collect();
        rows.sort_by_key(|(id, _)| id.as_str());
        let contents = rows
            .into_iter()
            .map(|(id, record)| {
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{}",
                    id,
                    record.version,
                    record.enabled,
                    record.initialized,
                    record.last_result.replace(['\t', '\n'], " "),
                    record
                        .last_failure
                        .as_deref()
                        .unwrap_or("")
                        .replace(['\t', '\n'], " "),
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, contents)?;
        fs::rename(temporary, path)
    }
}

fn parse_records(contents: &str) -> HashMap<ExtensionId, ExtensionLifecycleRecord> {
    contents
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(6, '\t');
            let id = ExtensionId::new(fields.next()?).ok()?;
            let version = fields.next()?.to_owned();
            let enabled = fields.next()?.parse().ok()?;
            let initialized = fields.next()?.parse().ok()?;
            let last_result = fields.next()?.to_owned();
            let failure = fields.next().unwrap_or_default();
            Some((
                id,
                ExtensionLifecycleRecord {
                    version,
                    enabled,
                    initialized,
                    last_result,
                    last_failure: (!failure.is_empty()).then(|| failure.to_owned()),
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
