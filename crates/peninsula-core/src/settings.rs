//! Versioned, atomic host storage for ordinary extension settings.
use peninsula_contracts::{
    ContributionDescriptor, ExtensionDescriptor, ExtensionId, ReloadPolicy, SettingSchema, Settings,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Record {
    version: u32,
    values: Settings,
}

pub(crate) struct SettingsSpec<'a> {
    id: &'a ExtensionId,
    version: u32,
    schema: &'a [SettingSchema],
}

impl<'a> From<&'a ExtensionDescriptor> for SettingsSpec<'a> {
    fn from(descriptor: &'a ExtensionDescriptor) -> Self {
        Self {
            id: &descriptor.id,
            version: descriptor.settings_version,
            schema: &descriptor.settings,
        }
    }
}

impl<'a> From<&'a ContributionDescriptor> for SettingsSpec<'a> {
    fn from(descriptor: &'a ContributionDescriptor) -> Self {
        Self {
            id: &descriptor.id,
            version: descriptor.settings_version,
            schema: &descriptor.settings,
        }
    }
}

#[derive(Debug)]
pub enum SettingsWriteError {
    Validation(String),
    Persistence(String),
}

impl std::fmt::Display for SettingsWriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Validation(error) => write!(f, "配置校验失败：{error}"),
            Self::Persistence(error) => write!(f, "配置写入失败：{error}"),
        }
    }
}

impl std::error::Error for SettingsWriteError {}

pub struct SettingsStore {
    path: PathBuf,
    records: BTreeMap<String, Record>,
    writable: bool,
}

impl SettingsStore {
    pub fn open(path: PathBuf) -> Self {
        let loaded = match fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).map_err(io::Error::other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(error),
        };
        let (records, writable) = match loaded {
            Ok(records) => (records, true),
            Err(error) => {
                eprintln!("Unable to read extension settings: {error}");
                (BTreeMap::new(), false)
            }
        };
        Self {
            path,
            records,
            writable,
        }
    }

    pub(crate) fn defaults<'a>(descriptor: impl Into<SettingsSpec<'a>>) -> Settings {
        Self::default_values(&descriptor.into())
    }

    fn default_values(descriptor: &SettingsSpec<'_>) -> Settings {
        peninsula_contracts::settings_defaults(descriptor.schema)
    }

    pub(crate) fn load<'a>(
        &mut self,
        descriptor: impl Into<SettingsSpec<'a>>,
    ) -> Result<Settings, String> {
        let descriptor = descriptor.into();
        if !self.writable {
            return Err("settings file is unreadable".into());
        }
        let stored = self.records.get(descriptor.id.as_str());
        let seed = self.current_values(&descriptor)?;
        let values = Self::normalized(&descriptor, seed)?;
        // Leave an older saved record untouched until an explicit edit.
        if stored.is_none_or(|record| record.version == descriptor.version) {
            self.commit(&descriptor, values.clone())?;
        }
        Ok(values)
    }

    fn current_values(&self, descriptor: &SettingsSpec<'_>) -> Result<Settings, String> {
        match self.records.get(descriptor.id.as_str()) {
            Some(record) if record.version > descriptor.version => Err(format!(
                "settings for {} require a newer schema",
                descriptor.id
            )),
            Some(record) if record.version == descriptor.version => Ok(record.values.clone()),
            _ => Ok(Self::default_values(descriptor)),
        }
    }

    pub(crate) fn update<'a>(
        &mut self,
        descriptor: impl Into<SettingsSpec<'a>>,
        updates: Settings,
    ) -> Result<Vec<(String, ReloadPolicy)>, SettingsWriteError> {
        let descriptor = descriptor.into();
        let current = self
            .current_values(&descriptor)
            .map_err(SettingsWriteError::Validation)?;
        let mut candidate = current.clone();
        candidate.extend(updates);
        let candidate =
            Self::normalized(&descriptor, candidate).map_err(SettingsWriteError::Validation)?;
        let changed: Vec<_> = descriptor
            .schema
            .iter()
            .filter(|field| current.get(&field.key) != candidate.get(&field.key))
            .map(|field| (field.key.clone(), field.reload_policy))
            .collect();
        // A normalized no-op does not rewrite the settings file.
        if !changed.is_empty() {
            self.commit(&descriptor, candidate)
                .map_err(SettingsWriteError::Persistence)?;
        }
        Ok(changed)
    }

    pub(crate) fn remove(&mut self, ids: &[ExtensionId]) -> Result<(), String> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut next = self.records.clone();
        for id in ids {
            next.remove(id.as_str());
        }
        if next != self.records {
            self.write(&next).map_err(|error| error.to_string())?;
            self.records = next;
        }
        Ok(())
    }

    pub(crate) fn values<'a>(&self, descriptor: impl Into<SettingsSpec<'a>>) -> Option<&Settings> {
        let descriptor = descriptor.into();
        self.records
            .get(descriptor.id.as_str())
            .filter(|record| record.version == descriptor.version)
            .map(|record| &record.values)
    }

    fn normalized(descriptor: &SettingsSpec, values: Settings) -> Result<Settings, String> {
        let mut complete = Self::default_values(descriptor);
        for (key, value) in values {
            let field = descriptor
                .schema
                .iter()
                .find(|field| field.key == key)
                .ok_or_else(|| format!("unknown setting {key} in {}", descriptor.id))?;
            field.validate(&value)?;
            complete.insert(key, value);
        }
        Ok(complete)
    }

    fn commit(&mut self, descriptor: &SettingsSpec, values: Settings) -> Result<(), String> {
        let id = descriptor.id.as_str();
        let record = Record {
            version: descriptor.version,
            values,
        };
        if self.records.get(id) == Some(&record) {
            return Ok(());
        }
        if !self.writable {
            return Err("extension settings file is unreadable".into());
        }
        let mut next = self.records.clone();
        next.insert(id.to_owned(), record);
        self.write(&next).map_err(|error| error.to_string())?;
        self.records = next;
        Ok(())
    }

    fn write(&self, records: &BTreeMap<String, Record>) -> io::Result<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| io::Error::other("missing settings directory"))?;
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(&mut temp, records)?;
        temp.write_all(b"\n")?;
        temp.as_file().sync_all()?;
        temp.persist(&self.path).map_err(|error| error.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
