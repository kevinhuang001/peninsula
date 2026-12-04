use peninsula_contracts::{ExtensionId, Settings};
use peninsula_extension::RuntimeExtension;
use std::{
    collections::{BTreeMap, HashSet},
    time::Instant,
};

/// All feature implementations are registered through this host collection.
/// It routes by extension IDs and keeps feature logic out of App and Capsule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifecycleState {
    Registered,
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
}

pub(super) struct ExtensionInstance {
    pub(super) id: ExtensionId,
    pub(super) runtime: Box<dyn RuntimeExtension>,
    pub(super) state: LifecycleState,
    pub(super) generation: u64,
    pub(super) dynamic_revision: Option<u64>,
    pub(super) last_update: Option<Instant>,
    pub(super) owned_tasks: HashSet<String>,
    pub(super) active_contributions: BTreeMap<ExtensionId, Settings>,
}

impl ExtensionInstance {
    pub(super) fn new(id: ExtensionId, runtime: Box<dyn RuntimeExtension>) -> Self {
        Self {
            id,
            runtime,
            state: LifecycleState::Registered,
            generation: 0,
            dynamic_revision: None,
            last_update: None,
            owned_tasks: HashSet::new(),
            active_contributions: BTreeMap::new(),
        }
    }
}
