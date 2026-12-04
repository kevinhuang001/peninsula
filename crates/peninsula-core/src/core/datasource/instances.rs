use super::*;

impl DataSourceManager {
    pub fn open(data_dir: &Path) -> Self {
        let root = data_dir.join("data-sources");
        let definitions_dir = root.join("definitions");
        let definitions_dir_error = fs::create_dir_all(&definitions_dir)
            .err()
            .map(|error| format!("无法准备定义目录：{error}"));
        let (configs, config_error): (BTreeMap<String, SourceConfig>, _) =
            read_json(&root.join("instances.json"));
        let (states, state_error): (BTreeMap<String, SavedState>, _) =
            read_json(&root.join("state.json"));
        let mut storage_read_error = config_error.or(state_error).or(definitions_dir_error);
        let mut definition_errors = Vec::new();
        let now = Instant::now();
        let mut sources = BTreeMap::new();
        if let Err(error) = fs::read_dir(&definitions_dir) {
            storage_read_error.get_or_insert_with(|| format!("无法列出定义目录：{error}"));
        }
        if let Ok(entries) = fs::read_dir(&definitions_dir) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .strip_suffix(".pds.json")
                    .is_none()
                {
                    continue;
                }
                let Ok(text) = fs::read_to_string(entry.path()) else {
                    definition_errors.push(format!("无法读取定义文件：{}", entry.path().display()));
                    continue;
                };
                let definition = match Definition::parse(&text) {
                    Ok(definition) => definition,
                    Err(error) => {
                        definition_errors
                            .push(format!("定义文件 {} 无效：{error}", entry.path().display()));
                        continue;
                    }
                };
                if entry.file_name().to_string_lossy() != format!("{}.pds.json", definition.id) {
                    definition_errors.push(format!(
                        "定义文件名与数据源 ID 不匹配：{}",
                        entry.path().display()
                    ));
                    continue;
                }
                let id = definition.id.clone();
                let mut config = configs.get(&id).cloned().unwrap_or_else(|| {
                    new_config(&definition, definition.origin().unwrap_or_default(), false)
                });
                if !(schema::MIN_REFRESH.as_millis() as u64..=MAX_REFRESH_INTERVAL_MS)
                    .contains(&config.refresh_interval_ms)
                {
                    storage_read_error.get_or_insert_with(|| {
                        format!("数据源 {id} 的刷新间隔无效，实例文件已保留")
                    });
                    config.refresh_interval_ms = DEFAULT_REFRESH_INTERVAL_MS;
                }
                config
                    .inputs
                    .retain(|key, _| definition.inputs.contains_key(key));
                for (key, input) in &definition.inputs {
                    if !config.inputs.contains_key(key) {
                        if let Some(value) = &input.default {
                            config.inputs.insert(key.clone(), value.clone());
                        }
                    }
                }
                let icon_warning = definition
                    .icon
                    .as_ref()
                    .and_then(|icon| validate_icon_data(icon).err());
                let state = states.get(&id).cloned().unwrap_or_default();
                let next_refresh = restored_next_refresh(now, &config, &state);
                sources.insert(
                    id.clone(),
                    ManagedSource {
                        definition,
                        config,
                        state,
                        capsule: false,
                        active_alerts: false,
                        alert_interval_ms: DEFAULT_MIN_ALERT_INTERVAL_MS,
                        metric_switches: BTreeMap::new(),
                        next_refresh,
                        last_request: None,
                        in_flight: None,
                        generation: 0,
                        retry_count: 0,
                        force_refresh: false,
                        manual_refresh: false,
                        icon_warning,
                    },
                );
            }
        }
        Self {
            root,
            sources,
            requests: RequestQueue::new(),
            catalog_revision: 0,
            definition_revision: 0,
            storage_read_error,
            storage_write_error: None,
            definition_errors,
        }
    }

    pub fn storage_error(&self) -> Option<&str> {
        self.storage_read_error
            .as_deref()
            .or(self.storage_write_error.as_deref())
            .or_else(|| self.definition_errors.first().map(String::as_str))
    }

    pub fn import(
        &mut self,
        definition: Definition,
        allow_private_network: bool,
    ) -> Result<bool, String> {
        definition.validate()?;
        let id = definition.id.clone();
        let origin = definition.origin()?;
        let config = self.sources.get(&id).map_or_else(
            || new_config(&definition, origin.clone(), allow_private_network),
            |old| {
                let mut config = old.config.clone();
                config.origin = origin.clone();
                config.allow_private_network = allow_private_network;
                config.inputs.retain(|key, value| {
                    definition
                        .inputs
                        .get(key)
                        .is_some_and(|input| validate_runtime_input(input, value).is_ok())
                });
                for (key, input) in &definition.inputs {
                    if !config.inputs.contains_key(key) {
                        if let Some(default) = &input.default {
                            config.inputs.insert(key.clone(), default.clone());
                        }
                    }
                }
                config
            },
        );
        let previous = self.sources.remove(&id);
        let replaced = previous.is_some();
        let in_flight = previous
            .as_ref()
            .and_then(|source| source.in_flight.clone());
        let generation = previous
            .as_ref()
            .map_or(0, |source| source.generation.wrapping_add(1));
        let state = previous.as_ref().map_or_else(SavedState::default, |old| {
            if old.definition.origin().ok() == Some(origin.clone())
                && old.definition.request == definition.request
                && old.definition.requests == definition.requests
                && old.definition.value.as_ref().map(|v| &v.path)
                    == definition.value.as_ref().map(|v| &v.path)
                && old
                    .definition
                    .values
                    .iter()
                    .map(|(key, metric)| (key, &metric.value.path))
                    .eq(definition
                        .values
                        .iter()
                        .map(|(key, metric)| (key, &metric.value.path)))
            {
                old.state.clone()
            } else {
                SavedState {
                    last_alert_ms: old.state.last_alert_ms,
                    ..SavedState::default()
                }
            }
        });
        let capsule = previous.as_ref().is_some_and(|old| old.capsule);
        let icon_warning = definition
            .icon
            .as_ref()
            .and_then(|icon| validate_icon_data(icon).err());
        if let Some(source) = &previous {
            source.cancel_request();
        }
        let now = Instant::now();
        self.sources.insert(
            id.clone(),
            ManagedSource {
                definition,
                config,
                state,
                capsule,
                active_alerts: false,
                alert_interval_ms: DEFAULT_MIN_ALERT_INTERVAL_MS,
                metric_switches: previous
                    .as_ref()
                    .map_or_else(BTreeMap::new, |old| old.metric_switches.clone()),
                next_refresh: now,
                last_request: None,
                in_flight,
                generation,
                retry_count: 0,
                force_refresh: false,
                manual_refresh: false,
                icon_warning,
            },
        );
        if let Err(error) = self.save_all() {
            self.sources.remove(&id);
            if let Some(previous) = previous {
                self.sources.insert(id.clone(), previous);
            } else {
                let _ = fs::remove_file(self.definition_path(&id));
            }
            let _ = self.save_all();
            return Err(error);
        }
        self.definition_errors
            .retain(|error| !error.contains(&format!("{id}.pds.json")));
        self.catalog_revision = self.catalog_revision.wrapping_add(1);
        self.definition_revision = self.definition_revision.wrapping_add(1);
        Ok(replaced)
    }
}

impl DataSourceManager {
    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let source = self.sources.remove(id).ok_or("数据源不存在")?;
        source.cancel_request();
        if let Err(error) = self.save_all() {
            self.sources.insert(id.to_owned(), source);
            let _ = self.save_all();
            return Err(error);
        }
        let path = self.definition_path(id);
        if let Err(error) = fs::remove_file(&path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                self.sources.insert(id.to_owned(), source);
                let _ = self.save_all();
                return Err(error.to_string());
            }
        }
        self.catalog_revision = self.catalog_revision.wrapping_add(1);
        self.definition_revision = self.definition_revision.wrapping_add(1);
        Ok(())
    }
}

pub(super) fn new_config(
    definition: &Definition,
    origin: String,
    allow_private_network: bool,
) -> SourceConfig {
    SourceConfig {
        enabled: false,
        refresh_interval_ms: DEFAULT_REFRESH_INTERVAL_MS,
        allow_private_network,
        origin,
        inputs: definition
            .inputs
            .iter()
            .filter_map(|(key, input)| input.default.clone().map(|value| (key.clone(), value)))
            .collect(),
    }
}
