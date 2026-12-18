use std::collections::{HashMap, HashSet};

use crate::event::RunId;
use crate::model::FlowId;
use crate::model::engine::ActiveRunEntry;

#[derive(Default)]
pub(in crate::model::engine) struct ActiveRunsState {
    pub(in crate::model::engine) runs: HashMap<RunId, ActiveRunEntry>,
    /// Prevents two concurrent runs on the same `(flow_id, context_key)` (chat or task).
    pub(in crate::model::engine) contexts: HashSet<(FlowId, String)>,
}
