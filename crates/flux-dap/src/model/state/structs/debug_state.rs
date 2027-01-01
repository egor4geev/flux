use super::super::{Console, Tree, VariablePath, VariableRow, Watch};
use crate::api::*;
use std::collections::{HashMap, HashSet};
/// Session snapshot, selection and follow-up requests, independent of the window and transport.
#[derive(Default)]
pub struct DebugState {
    pub(in crate::model::state) status: Option<DebugStatus>,
    pub(in crate::model::state) caps: Capabilities,
    pub(in crate::model::state) threads: Vec<DebugThread>,
    pub(in crate::model::state) thread: Option<ThreadId>,
    pub(in crate::model::state) frame: Option<FrameId>,
    pub(in crate::model::state) focus: Option<ThreadId>,
    pub(in crate::model::state) stacks: HashMap<ThreadId, Vec<StackFrame>>,
    pub(in crate::model::state) more: HashSet<ThreadId>,
    pub(in crate::model::state) trees: HashMap<FrameId, Tree>,
    pub(in crate::model::state) owners: HashMap<VariablesRef, FrameId>,
    pub(in crate::model::state) open: HashMap<VariablePath, bool>,
    pub(in crate::model::state) stale: Vec<VariableRow>,
    pub(in crate::model::state) identity:
        Option<(ThreadId, usize, String, Option<std::path::PathBuf>)>,
    pub(in crate::model::state) watches: Vec<Watch>,
    pub(in crate::model::state) requests: HashMap<u64, Option<(FrameId, String)>>,
    pub(in crate::model::state) next: u64,
    pub(in crate::model::state) console: Console,
    pub(in crate::model::state) answers: HashMap<BreakpointId, BreakpointAnswer>,
    pub(in crate::model::state) watch_tree: Tree,
    pub(in crate::model::state) objects: std::collections::BTreeMap<u64, Tree>,
    pub(in crate::model::state) repl: HashMap<u64, FrameId>,
}
