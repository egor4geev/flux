use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::model::{FlowId, WorkKind};

#[derive(Debug, Clone)]
pub(in crate::model::engine) struct ActiveRunEntry {
    pub(in crate::model::engine) flow_id: FlowId,
    pub(in crate::model::engine) context_key: String,
    pub(in crate::model::engine) work_kind: WorkKind,
    pub(in crate::model::engine) cancel: Arc<AtomicBool>,
}
