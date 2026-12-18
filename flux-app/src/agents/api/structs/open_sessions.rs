//! The open sessions of a project, as they come back (`agents::history`).

use std::collections::BTreeMap;

use crate::agents::history::SessionPlace;

/// The open sessions of a project, as they come back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenSessions {
    /// The chats in the editor's tabs, in their order.
    pub sessions: Vec<(String, SessionPlace)>,
    /// The active one (a context coming back, part 10.3).
    pub active: Option<String>,
    /// Agent ID for each open session (missing entries default to `"claude"`).
    pub agents: BTreeMap<String, String>,
}
