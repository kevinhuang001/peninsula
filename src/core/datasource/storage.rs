use super::DataSourceManager;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

impl DataSourceManager {
    pub(super) fn definition_path(&self, id: &str) -> PathBuf {
        self.root.join("definitions").join(format!("{id}.pds.json"))
    }

    pub(super) fn save_all(&mut self) -> Result<(), String> {
        if let Some(error) = &self.storage_read_error {
            return Err(format!("存储文件有错误，已保留原文件且暂停写入：{error}"));
        }
        let mut configs = BTreeMap::new();
        let mut states = BTreeMap::new();
        for (id, source) in &self.sources {
            configs.insert(id.clone(), source.config.clone());
            states.insert(id.clone(), source.state.clone());
        }
        let mut files = vec![
            json_file(&self.root.join("instances.json"), &configs)?,
            json_file(&self.root.join("state.json"), &states)?,
        ];
        for source in self.sources.values() {
            files.push(json_file(
                &self.definition_path(&source.definition.id),
                &source.definition,
            )?);
        }
        match write_batch_atomic(files) {
            Ok(()) => {
                self.storage_write_error = None;
                Ok(())
            }
            Err(error) => {
                self.storage_write_error = Some(error.clone());
                Err(error)
            }
        }
    }

    pub(super) fn save_state(&mut self) -> Result<(), String> {
        if let Some(error) = &self.storage_read_error {
            return Err(format!("存储文件有错误，已保留原文件且暂停写入：{error}"));
        }
        let states = self
            .sources
            .iter()
            .map(|(id, source)| (id.clone(), source.state.clone()))
            .collect::<BTreeMap<_, _>>();
        let result = write_json_atomic(&self.root.join("state.json"), &states);
        if let Err(error) = &result {
            self.storage_write_error = Some(error.clone());
        } else {
            self.storage_write_error = None;
        }
        result
    }
}

pub(super) fn read_json<T: for<'de> Deserialize<'de> + Default>(
    path: &Path,
) -> (T, Option<String>) {
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(value) => (value, None),
            Err(error) => (
                T::default(),
                Some(format!("{} 无法解析：{error}", path.display())),
            ),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (T::default(), None),
        Err(error) => (
            T::default(),
            Some(format!("{} 无法读取：{error}", path.display())),
        ),
    }
}

pub(super) fn json_file<T: Serialize>(
    path: &Path,
    value: &T,
) -> Result<(PathBuf, Vec<u8>), String> {
    serde_json::to_vec_pretty(value)
        .map(|bytes| (path.to_owned(), bytes))
        .map_err(|error| error.to_string())
}

pub(super) fn write_batch_atomic(files: Vec<(PathBuf, Vec<u8>)>) -> Result<(), String> {
    struct StagedFile {
        path: PathBuf,
        temp: tempfile::NamedTempFile,
        previous: Option<Vec<u8>>,
    }
    let mut staged = Vec::with_capacity(files.len());
    for (path, bytes) in files {
        let parent = path.parent().ok_or("存储路径无效")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let previous = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        // Importing a source used to rewrite every installed definition,
        // even when no definition changed. Each redundant file forced an
        // fsync on the UI thread. Reuse identical files to avoid stalls and
        // unnecessary disk wear, while preserving atomic updates for changes.
        if previous.as_deref() == Some(bytes.as_slice()) {
            continue;
        }
        let mut temp =
            tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
        use std::io::Write;
        temp.write_all(&bytes).map_err(|error| error.to_string())?;
        temp.as_file()
            .sync_all()
            .map_err(|error| error.to_string())?;
        staged.push(StagedFile {
            path,
            temp,
            previous,
        });
    }
    let mut committed: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    for file in staged {
        let StagedFile {
            path,
            temp,
            previous,
        } = file;
        if let Err(error) = temp.persist(&path) {
            let mut rollback_errors = Vec::new();
            for (path, previous) in committed.into_iter().rev() {
                let result = match previous {
                    Some(bytes) => write_bytes_atomic(&path, &bytes),
                    None => fs::remove_file(&path).map_err(|error| error.to_string()),
                };
                if let Err(error) = result {
                    rollback_errors.push(format!("{}: {error}", path.display()));
                }
            }
            let rollback = if rollback_errors.is_empty() {
                String::new()
            } else {
                format!("；回滚失败：{}", rollback_errors.join("；"))
            };
            return Err(format!(
                "保存 {} 失败：{}{rollback}",
                path.display(),
                error.error
            ));
        }
        committed.push((path, previous));
    }
    Ok(())
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("存储路径无效")?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    use std::io::Write;
    temp.write_all(bytes).map_err(|error| error.to_string())?;
    temp.as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    temp.persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

pub(super) fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    write_bytes_atomic(path, &bytes)
}
