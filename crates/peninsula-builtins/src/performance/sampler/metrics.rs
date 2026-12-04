use super::icons::IconCache;
use super::network::rate;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Instant,
};
use sysinfo::{Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System, UpdateKind};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ProcessIdentity {
    pid: Pid,
    started_at: u64,
}

impl ProcessIdentity {
    fn can_terminate(self) -> bool {
        let pid = self.pid.as_u32();
        pid > 1 && pid != std::process::id() && self.started_at != 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct ApplicationSnapshot {
    pub name: String,
    path: Option<PathBuf>,
    processes: Vec<ProcessIdentity>,
    pub icon: Option<peninsula_contracts::view::RasterImage>,
    /// Percentage of the whole machine, matching the overview CPU meter.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub cpu_percent: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    pub top_cpu: Vec<ApplicationSnapshot>,
    pub top_memory: Vec<ApplicationSnapshot>,
    pub ready: bool,
    pub gpu_percent: Option<f32>,
    pub download_bytes_per_second: f64,
    pub upload_bytes_per_second: f64,
}

pub struct MetricsSampler {
    system: System,
    networks: Networks,
    last_sample: Instant,
    last_received: u64,
    last_transmitted: u64,
    snapshot: Snapshot,
    sampled_once: bool,
    icons: IconCache,
}

impl Default for MetricsSampler {
    fn default() -> Self {
        Self {
            system: System::new(),
            networks: Networks::new_with_refreshed_list(),
            last_sample: Instant::now(),
            last_received: 0,
            last_transmitted: 0,
            snapshot: Snapshot::default(),
            sampled_once: false,
            icons: IconCache::default(),
        }
    }
}

impl MetricsSampler {
    pub fn start(
        tasks: &peninsula_sdk::execution::tasks::TaskScope,
        interval: std::time::Duration,
        details: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> std::io::Result<peninsula_sdk::execution::worker::Worker<Snapshot>> {
        let mut sampler = None;
        peninsula_sdk::execution::worker::Worker::spawn_scoped_latest(
            tasks,
            "system-monitor",
            interval,
            move |_| {
                sampler
                    .get_or_insert_with(Self::default)
                    .sample(details.load(std::sync::atomic::Ordering::Relaxed))
            },
        )
    }
    fn sample(&mut self, details: bool) -> Snapshot {
        self.system.refresh_cpu_all();
        self.snapshot.cpu_percent = self.system.global_cpu_usage();
        self.system.refresh_memory();
        self.snapshot.memory_used = self.system.used_memory();
        self.snapshot.memory_total = self.system.total_memory();
        if details {
            self.system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_cpu()
                    .with_memory()
                    .with_exe(UpdateKind::OnlyIfNotSet),
            );
            let cores = self.system.cpus().len().max(1) as f32;
            let processes: Vec<_> = self
                .system
                .processes()
                .iter()
                // Linux also exposes individual tasks here. Their RSS is shared
                // with the parent; listing them would duplicate memory and CPU.
                .filter(|(_, process)| process.thread_kind().is_none())
                .map(|(pid, process)| ApplicationSnapshot {
                    name: process.name().to_string_lossy().into_owned(),
                    path: process.exe().map(PathBuf::from),
                    processes: vec![ProcessIdentity {
                        pid: *pid,
                        started_at: process.start_time(),
                    }],
                    icon: None,
                    cpu_percent: if self.sampled_once {
                        (process.cpu_usage() / cores).clamp(0.0, 100.0)
                    } else {
                        0.0
                    },
                    memory_bytes: process.memory(),
                })
                .collect();
            let applications = aggregate_applications(processes);
            self.snapshot.top_cpu = ranked(applications.clone(), true);
            self.snapshot.top_memory = ranked(applications, false);
            for process in self
                .snapshot
                .top_cpu
                .iter_mut()
                .chain(self.snapshot.top_memory.iter_mut())
            {
                if let Some(exe) = process.path.as_deref() {
                    process.icon = self.icons.get(exe);
                }
            }
        } else {
            self.snapshot.top_cpu.clear();
            self.snapshot.top_memory.clear();
        }
        self.snapshot.ready = self.sampled_once;
        self.networks.refresh(true);
        let (received, transmitted) = self
            .networks
            .iter()
            .filter(|(name, _)| !is_loopback(name))
            .fold((0u64, 0u64), |(rx, tx), (_, data)| {
                (
                    rx.saturating_add(data.total_received()),
                    tx.saturating_add(data.total_transmitted()),
                )
            });
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample).as_secs_f64();
        if self.sampled_once {
            self.snapshot.download_bytes_per_second = rate(self.last_received, received, elapsed);
            self.snapshot.upload_bytes_per_second =
                rate(self.last_transmitted, transmitted, elapsed);
        }
        self.last_received = received;
        self.last_transmitted = transmitted;
        self.last_sample = now;
        self.sampled_once = true;
        self.snapshot.clone()
    }
}

impl ApplicationSnapshot {
    pub fn process_count(&self) -> usize {
        self.processes.len()
    }

    pub fn termination_key(&self) -> Option<String> {
        if self.processes.iter().any(|target| !target.can_terminate()) {
            return None;
        }
        let first = self.processes.first()?;
        let application = self
            .path
            .as_deref()
            .map_or_else(|| self.name.as_str().into(), path_key);
        Some(format!(
            "terminate:{}:{}:{application}",
            first.pid, first.started_at
        ))
    }

    /// Recheck the sampled identities before signalling any of the app's processes.
    pub fn terminate(&self) -> bool {
        let pids: Vec<_> = self.processes.iter().map(|target| target.pid).collect();
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&pids),
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
        );
        let mut success = true;
        for target in self
            .processes
            .iter()
            .filter(|target| target.can_terminate())
        {
            let Some(process) = system.process(target.pid) else {
                continue;
            };
            let expected = self.path.as_deref();
            let actual = process.exe().map(application_path);
            let same_application = match (expected, actual) {
                (Some(expected), Some(actual)) => path_key(expected) == path_key(actual),
                (None, _) => process.name() == self.name.as_str(),
                _ => false,
            };
            if process.start_time() == target.started_at && same_application {
                success &= if cfg!(any(target_os = "macos", target_os = "windows")) {
                    process.kill()
                } else {
                    process.kill_with(Signal::Term).unwrap_or(false)
                };
            }
        }
        success
    }
}

fn application_path(executable: &Path) -> &Path {
    // A helper can have its own nested bundle. Keep the outer app for both
    // aggregation and icon lookup.
    executable
        .ancestors()
        .filter(|path| path.extension().is_some_and(|extension| extension == "app"))
        .last()
        .unwrap_or(executable)
}

fn path_key(path: &Path) -> std::borrow::Cow<'_, str> {
    let key = path.to_string_lossy();
    if cfg!(target_os = "windows") {
        key.to_lowercase().into()
    } else {
        key
    }
}

fn aggregate_applications(processes: Vec<ApplicationSnapshot>) -> Vec<ApplicationSnapshot> {
    let mut groups: HashMap<String, ApplicationSnapshot> = HashMap::new();
    for mut process in processes {
        if let Some(path) = &mut process.path {
            let bundle = application_path(path);
            if bundle != path {
                *path = bundle.to_owned();
            }
            if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                process.name = name.to_owned();
            }
        }
        let key = match &process.path {
            Some(path) => path_key(path).into_owned(),
            None => format!("unknown:{}", process.name),
        };
        if let Some(app) = groups.get_mut(&key) {
            app.cpu_percent = (app.cpu_percent + process.cpu_percent).min(100.0);
            app.memory_bytes = app.memory_bytes.saturating_add(process.memory_bytes);
            app.processes.append(&mut process.processes);
        } else {
            groups.insert(key, process);
        }
    }
    groups
        .into_values()
        .map(|mut app| {
            app.processes.sort_unstable();
            app
        })
        .collect()
}

pub(super) fn ranked(
    mut processes: Vec<ApplicationSnapshot>,
    cpu: bool,
) -> Vec<ApplicationSnapshot> {
    processes.sort_by(|a, b| {
        let order = if cpu {
            b.cpu_percent.total_cmp(&a.cpu_percent)
        } else {
            b.memory_bytes.cmp(&a.memory_bytes)
        };
        order.then_with(|| a.processes.first().cmp(&b.processes.first()))
    });
    processes.truncate(10);
    processes
}

fn is_loopback(name: &str) -> bool {
    matches!(name, "lo" | "lo0" | "Loopback Pseudo-Interface 1")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod process_tests;

#[cfg(test)]
mod application_tests;
