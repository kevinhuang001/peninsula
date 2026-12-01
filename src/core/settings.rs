//! Versioned, atomic host storage for ordinary extension settings.
use crate::extension::{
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
        descriptor
            .schema
            .iter()
            .filter_map(|field| {
                field
                    .default
                    .clone()
                    .map(|default| (field.key.clone(), default))
            })
            .collect()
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
    ) -> Result<Vec<(String, ReloadPolicy)>, String> {
        let descriptor = descriptor.into();
        let current = self.current_values(&descriptor)?;
        let mut candidate = current.clone();
        candidate.extend(updates);
        let candidate = Self::normalized(&descriptor, candidate)?;
        let changed: Vec<_> = descriptor
            .schema
            .iter()
            .filter(|field| current.get(&field.key) != candidate.get(&field.key))
            .map(|field| (field.key.clone(), field.reload_policy))
            .collect();
        // General settings saves can submit unchanged forms for every extension.
        if !changed.is_empty() {
            self.commit(&descriptor, candidate)?;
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
mod tests {
    use super::*;
    use crate::extension::{ContributionKind, ExtensionRegistry, SettingSchema, SettingValue as V};

    fn descriptor(version: u32, key: &str) -> ExtensionDescriptor {
        let contribution = crate::extension::ContributionDescriptor::builtin(
            "test.settings/widget",
            ContributionKind::Widget,
            "Test",
            "",
            true,
            0,
        );
        ExtensionDescriptor::builtin("test.settings", "Test", "", vec![contribution]).with_settings(
            version,
            vec![
                SettingSchema::new(key, V::Integer(1000), "Interval").range(250.0, 10_000.0),
                SettingSchema {
                    reload_policy: ReloadPolicy::Restart,
                    ..SettingSchema::new("startup_mode", V::Boolean(false), "Startup mode")
                },
                SettingSchema {
                    options: vec!["capsule".into(), "detailed".into()],
                    reload_policy: ReloadPolicy::Reload,
                    ..SettingSchema::new("mode", V::Enum("capsule".into()), "Appearance")
                },
            ],
        )
    }

    #[test]
    fn seeds_once_validates_atomically_and_reloads_all_policies() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let descriptor = descriptor(1, "interval");
        let mut host = SettingsStore::open(path.clone());
        let values = host.load(&descriptor).unwrap();
        assert_eq!(values["mode"], V::Enum("capsule".into()));
        assert_eq!(values["interval"], V::Integer(1000));
        let before = fs::read(&path).unwrap();
        assert!(host
            .update(
                &descriptor,
                [
                    ("interval".into(), V::Integer(249)),
                    ("startup_mode".into(), V::Boolean(true))
                ]
                .into()
            )
            .is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(host.values(&descriptor).unwrap(), &values);
        assert_eq!(
            host.update(
                &descriptor,
                [
                    ("interval".into(), V::Integer(2000)),
                    ("startup_mode".into(), V::Boolean(true)),
                    ("mode".into(), V::Enum("detailed".into())),
                ]
                .into()
            )
            .unwrap(),
            [
                ("interval".into(), ReloadPolicy::Live),
                ("startup_mode".into(), ReloadPolicy::Restart),
                ("mode".into(), ReloadPolicy::Reload),
            ]
        );
        let values = SettingsStore::open(path).load(&descriptor).unwrap();
        assert_eq!(values["interval"], V::Integer(2000));
        assert_eq!(values["mode"], V::Enum("detailed".into()));
        assert_eq!(values["startup_mode"], V::Boolean(true));
    }

    #[test]
    fn older_records_use_current_defaults_until_edited_and_newer_records_are_protected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut host = SettingsStore::open(path.clone());
        let old = descriptor(1, "interval");
        let current = descriptor(2, "refresh_interval");
        host.update(&old, [("interval".into(), V::Integer(2500))].into())
            .unwrap();
        let original = fs::read(&path).unwrap();

        assert_eq!(
            host.load(&current).unwrap()["refresh_interval"],
            V::Integer(1000)
        );
        assert!(host.values(&current).is_none());
        assert!(host
            .update(&current, SettingsStore::defaults(&current))
            .unwrap()
            .is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);

        host.update(
            &current,
            [("refresh_interval".into(), V::Integer(3000))].into(),
        )
        .unwrap();
        let saved = fs::read(&path).unwrap();
        assert_eq!(
            host.values(&current).unwrap()["refresh_interval"],
            V::Integer(3000)
        );
        assert!(host.load(&old).is_err());
        assert!(host.update(&old, Settings::new()).is_err());
        assert_eq!(fs::read(path).unwrap(), saved);
    }

    #[test]
    fn unreadable_file_is_never_overwritten_and_bad_defaults_fail_registration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, b"{damaged").unwrap();
        let mut host = SettingsStore::open(path.clone());
        let mut descriptor = descriptor(1, "interval");
        assert!(host.load(&descriptor).is_err());
        assert_eq!(fs::read(path).unwrap(), b"{damaged");
        descriptor.settings[0].default = Some(V::Float(f64::NAN));
        assert!(ExtensionRegistry::default().register(descriptor).is_err());
    }
    #[test]
    fn first_dynamic_contribution_edit_seeds_a_valid_record_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("contribution-settings.json");
        let entry = crate::extension::ContributionDescriptor::builtin(
            "test.market/assets/stock/TEST/price-alert",
            ContributionKind::Notification,
            "TEST Price Alert",
            "bell",
            false,
            0,
        )
        .with_settings(
            1,
            vec![
                SettingSchema::new("threshold", V::Float(0.0), "Target"),
                SettingSchema {
                    options: vec!["above".into(), "below".into()],
                    ..SettingSchema::new("condition", V::Enum("above".into()), "Condition")
                },
            ],
        );
        let mut store = SettingsStore::open(path.clone());
        // A schema-invalid edit must not leave a half-initialized record.
        assert!(store
            .update(&entry, [("unknown".into(), V::Boolean(true)),].into())
            .is_err());
        assert!(store.values(&entry).is_none());
        assert!(!path.exists());

        store
            .update(&entry, [("threshold".into(), V::Float(150.5))].into())
            .unwrap();
        assert_eq!(
            store.values(&entry).unwrap().get("threshold"),
            Some(&V::Float(150.5)),
        );
        assert_eq!(
            store.values(&entry).unwrap().get("condition"),
            Some(&V::Enum("above".into())),
        );
        let stored = SettingsStore::open(path).load(&entry).unwrap();
        assert_eq!(stored["threshold"], V::Float(150.5));
    }
}
