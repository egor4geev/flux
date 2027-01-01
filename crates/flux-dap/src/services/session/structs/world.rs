use super::super::{Batch, Control};
use crate::api::*;
use std::{collections::BTreeMap, sync::Arc};
pub(in crate::services::session) struct World {
    pub(in crate::services::session) control: Arc<Control>,
    pub(in crate::services::session) events: Batch,
    pub(in crate::services::session) points: Vec<Breakpoint>,
    pub(in crate::services::session) filters: Option<Vec<String>>,
    pub(in crate::services::session) threads: BTreeMap<u64, Vec<DebugThread>>,
    pub(in crate::services::session) answers: BTreeMap<(u64, BreakpointId), BreakpointAnswer>,
    pub(in crate::services::session) next: u64,
    pub(in crate::services::session) running: bool,
    pub(in crate::services::session) children: Vec<(StartKind, serde_json::Value, Option<String>)>,
    pub(in crate::services::session) paths: super::super::Paths,
    pub(in crate::services::session) page: Option<serde_json::Value>,
    pub(in crate::services::session) candidate: Option<(String, std::time::Instant)>,
    pub(in crate::services::session) names: BTreeMap<u64, String>,
    pub(in crate::services::session) stepping: Option<ThreadId>,
}
