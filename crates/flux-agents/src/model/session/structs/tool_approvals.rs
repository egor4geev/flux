use std::collections::{HashMap, HashSet};

use crate::model::session::WaitingApproval;

/// What the user is asked about Flux's own tools in a chat, and what they allowed there.
#[derive(Default)]
pub(in crate::model::session) struct ToolApprovals {
    /// The cards in sight.
    pub(in crate::model::session) waiting: Vec<WaitingApproval>,
    /// The keys of what was allowed for the whole session; gone with it.
    pub(in crate::model::session) granted: HashSet<String>,
    /// The steps of the conversation behind the calls, where the agent names them.
    pub(in crate::model::session) steps: HashMap<String, String>,
}
