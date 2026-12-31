use crate::api::{BlockedCall, TaintSource};

/// What a chat has read from outside, and what that has stopped.
#[derive(Default)]
pub(in crate::model::session) struct Taint {
    /// The first text of other people in the conversation; it stays there, so this does too.
    pub(in crate::model::session) source: Option<TaintSource>,
    /// The last call refused because of it, until the user puts the note about it away.
    pub(in crate::model::session) blocked: Option<BlockedCall>,
}
