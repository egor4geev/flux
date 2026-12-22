use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::api::{FluxOpConfig, RunId};
use crate::model::{FlowId, NodeId};

/// Request passed to [`FluxOpsHost::execute`] for built-in Flux operations (`FluxOp` nodes).
///
/// [`FluxOpsHost::execute`]: crate::FluxOpsHost::execute
#[derive(Debug, Clone)]
pub struct FluxOpRequest {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub project_path: Option<PathBuf>,
    pub op: FluxOpConfig,
    pub rendered_branch: Option<String>,
    pub tainted_by_foreign_text: bool,
    pub cancel: Arc<AtomicBool>,
}
