//! Durable snapshots let settings show dynamic contributions without starting their owner.
use crate::extensions::registry::ExtensionRegistry;
use peninsula_contracts::{ContributionDescriptor, ExtensionId};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

type Snapshots = BTreeMap<ExtensionId, Vec<ContributionDescriptor>>;

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct SavedCatalog {
    snapshots: Snapshots,
}

pub(super) struct ContributionCatalog {
    path: Option<PathBuf>,
    writable: bool,
}

impl ContributionCatalog {
    pub(super) fn load(path: Option<PathBuf>, registry: &mut ExtensionRegistry) -> Self {
        let mut writable = true;
        if let Some(path) = path.as_deref() {
            match read(path) {
                Ok(saved) => {
                    for (owner, entries) in saved.snapshots {
                        if registry.extension(&owner).is_some() {
                            if let Err(error) = registry.sync_dynamic(&owner, entries) {
                                eprintln!("Unable to restore contributions for {owner}: {error}");
                                writable = false;
                            }
                        }
                    }
                }
                Err(error) => {
                    eprintln!("Unable to read contribution catalog: {error}");
                    writable = false;
                }
            }
        }
        Self { path, writable }
    }

    pub(super) fn save(&self, registry: &ExtensionRegistry) -> io::Result<()> {
        // A rejected cache is kept intact. Live discovery still works in this session.
        if !self.writable {
            return Ok(());
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("missing catalog directory"))?;
        fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(
            &mut temp,
            &SavedCatalog {
                snapshots: registry.dynamic_snapshots(),
            },
        )?;
        temp.write_all(b"\n")?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|error| error.error)?;
        Ok(())
    }
}

fn read(path: &Path) -> io::Result<SavedCatalog> {
    match fs::read(path) {
        Ok(contents) => serde_json::from_slice(&contents).map_err(io::Error::other),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(SavedCatalog::default()),
        Err(error) => Err(error),
    }
}
