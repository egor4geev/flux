//! The plugin's answer to a request.

/// The plugin's answer to a request.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteAnswer {
    /// Allow: once (none), or with one of the request's `choices` (its id).
    Allow { choice: Option<String> },
    /// Refuse; the message goes to Claude (empty — Flux's own).
    Deny { message: String },
    /// The answers to the questions, in their order: the chosen labels, or the user's own text.
    Answers(Vec<Vec<String>>),
    /// Approve the plan: then accept the edits, or ask for each.
    ApprovePlan { accept_edits: bool },
    /// Don't approve: Claude keeps planning with this feedback.
    KeepPlanning(String),
}
