use crate::api::TaintSource;

/// Why a tool of Flux may not act.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApprovalRefusal {
    /// The user said no; what they wrote with it, if anything.
    Declined(String),
    /// The chat has read text of other people: nothing it asks for runs.
    Tainted(TaintSource),
    /// The chat's mode refuses whatever it would ask about.
    NeverAsks,
    /// An automation or a chat that only reads: nobody to ask there.
    Unattended,
    /// The call is gone: the turn was stopped, the chat closed.
    Withdrawn,
}
