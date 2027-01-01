use crate::api::{ApprovalFact, ApprovalGrant};

/// What the user is asked before one of Flux's own tools acts: a card in the chat, the same for
/// every agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolApproval {
    /// The tool: `debug_launch`.
    pub tool: String,
    /// What it is about in a few words, for the console and for what the chat keeps of the answer:
    /// the configuration's name, the expression.
    pub subject: String,
    /// What will run, whole: the command, the expression.
    pub code: String,
    /// More to decide by.
    pub facts: Vec<(ApprovalFact, String)>,
    /// None — the user is asked every time.
    pub grant: Option<ApprovalGrant>,
}
