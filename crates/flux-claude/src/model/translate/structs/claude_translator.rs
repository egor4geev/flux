use std::collections::{HashMap, HashSet};

use flux_agent::session::{Pending, ToolCall, ToolState};
use serde_json::Value;

use crate::model::translate::StreamSlot;

/// Stateful protocol translator for one Claude Code session (or transcript replay).
#[derive(Debug, Default)]
pub struct ClaudeTranslator {
    pub(in crate::model::translate) streaming: HashMap<usize, StreamSlot>,
    pub(in crate::model::translate) partial_inputs: HashMap<String, String>,
    pub(in crate::model::translate) started_tools: HashSet<String>,
    pub(in crate::model::translate) tool_calls: HashMap<String, ToolCall>,
    pub(in crate::model::translate) tool_inputs: HashMap<String, Value>,
    pub(in crate::model::translate) tool_states: HashMap<String, ToolState>,
    pub(in crate::model::translate) task_count: usize,
    pub(in crate::model::translate) pending: HashMap<String, Pending>,
    pub(in crate::model::translate) modified_edits: HashMap<String, String>,
    pub(in crate::model::translate) queued_uuids: HashSet<String>,
    pub(in crate::model::translate) working: bool,
    pub(in crate::model::translate) is_idle: bool,
    pub(in crate::model::translate) process_cost: f64,
    pub(in crate::model::translate) has_state_events: bool,
    pub(in crate::model::translate) quiet: usize,
}
