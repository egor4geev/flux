use std::path::PathBuf;

use flux_agent::AgentId;
use flux_flow::{AgentRunRequest, AgentRunResult, FlowId, FlowNotification, RunId};
use serde_json::Value;

use crate::plugins::tools::FlowToolReply;

/// Commands sent from `flux-flow` background threads to `FlowsModel` on the GPUI main thread.
pub(crate) enum HostUiCommand {
    SetKeepAwake(bool),
    RefreshLimitsIfStale(String),
    StartAgentRun {
        request: Box<AgentRunRequest>,
        cwd: PathBuf,
        worktree_root: Option<PathBuf>,
        cargo_target_dir: Option<PathBuf>,
        reply: std::sync::mpsc::Sender<Result<AgentRunResult, String>>,
    },
    CancelAgentRun(RunId),
    CloseSession {
        agent_id: AgentId,
        session_id: String,
    },
    StartPluginTool {
        /// The flow whose action block calls: its bindings are the call's grants (API 0.9).
        flow_id: FlowId,
        plugin_id: String,
        tool_name: String,
        arguments: Value,
        auto_confirm: bool,
        started: std::sync::mpsc::Sender<Result<u64, String>>,
        outcome: std::sync::mpsc::Sender<FlowToolReply>,
    },
    CancelPluginTool(u64),
    Notify(FlowNotification),
}
