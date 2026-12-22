use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::event::RunIoSnapshot;
use crate::model::engine::TrackedSession;
use crate::model::{Flow, FlowId, NodeId, ProjectGroup};
use crate::storage::PersistedFlowState;

pub(in crate::model::engine) struct EngineState {
    pub(in crate::model::engine) flows: BTreeMap<FlowId, Flow>,
    pub(in crate::model::engine) project_groups: Vec<ProjectGroup>,
    pub(in crate::model::engine) persisted: PersistedFlowState,
    /// Monotonically incremented on every `persisted` mutation so an older snapshot on a slower
    /// thread can never overwrite a newer state on disk.
    pub(in crate::model::engine) generation: u64,
    pub(in crate::model::engine) io_history: VecDeque<RunIoSnapshot>,
    pub(in crate::model::engine) reusable_sessions:
        HashMap<(FlowId, NodeId, String), TrackedSession>,
    /// Last firing (or enable-time seed) unix timestamp for each native `flux.timer` trigger node.
    pub(in crate::model::engine) timer_last_fire: HashMap<(FlowId, NodeId), u64>,
    pub(in crate::model::engine) keep_awake_held: bool,
}
