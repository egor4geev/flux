use std::time::SystemTime;

use crate::model::console::RowId;

/// Pure windowless input describing one session (live, unloaded, or saved) for tree projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::model::console) struct SessionNode {
    pub(in crate::model::console) row_id: RowId,
    pub(in crate::model::console) session_id: Option<String>,
    pub(in crate::model::console) agent_id: String,
    pub(in crate::model::console) title: String,
    pub(in crate::model::console) prompt: Option<String>,
    pub(in crate::model::console) modified: SystemTime,
    pub(in crate::model::console) in_now: bool,
    pub(in crate::model::console) archived: bool,
    pub(in crate::model::console) folder_id: Option<String>,
    pub(in crate::model::console) parent_session_id: Option<String>,
    pub(in crate::model::console) is_working: bool,
    pub(in crate::model::console) waiting_permission: bool,
    pub(in crate::model::console) waiting_question: bool,
    pub(in crate::model::console) unseen: bool,
}
