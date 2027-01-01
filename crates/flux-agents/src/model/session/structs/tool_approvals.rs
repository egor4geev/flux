use std::collections::{HashMap, HashSet};

use futures::channel::oneshot::Sender;

use crate::model::cards::Decision;
use crate::model::session::WaitingApproval;

/// What the user is asked about Flux's own tools in a chat, and what they allowed there.
#[derive(Default)]
pub(in crate::model::session) struct ToolApprovals {
    /// The calls the window works on: one that is dropped here has been taken back by the agent, and
    /// the window lets it go.
    pub(in crate::model::session) calls: HashMap<String, Sender<()>>,
    /// Asked before the conversation of another day was read: only then it is known whether the chat
    /// has read somebody else's text.
    pub(in crate::model::session) before_history: Vec<WaitingApproval>,
    /// The cards in sight.
    pub(in crate::model::session) waiting: Vec<WaitingApproval>,
    /// The keys of what was allowed for the whole session; gone with it.
    pub(in crate::model::session) granted: HashSet<String>,
    /// What the user said, wherever they said it, by the step of the conversation.
    pub(in crate::model::session) decided: HashMap<String, Decision>,
    /// The steps of the conversation behind the calls, where the agent names them.
    pub(in crate::model::session) steps: HashMap<String, String>,
}
