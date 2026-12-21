/// What decides whether a session may let its conversation go ([`may_unload`](crate::model::session::may_unload)).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::model::session) struct UnloadFacts {
    pub(in crate::model::session) in_memory: bool,
    pub(in crate::model::session) read_failed: bool,
    /// The conversation is saved by the agent (a session id to read it back by).
    pub(in crate::model::session) saved: bool,
    /// An automation's session, a builder's chat, a flow step's history, a draft.
    pub(in crate::model::session) special: bool,
    /// Idle, or stopped cleanly.
    pub(in crate::model::session) idle: bool,
    pub(in crate::model::session) pending: bool,
    pub(in crate::model::session) background: bool,
    /// `!` commands running or waiting to be handed over, an edited message restarting, messages
    /// waiting for the country check or for a read.
    pub(in crate::model::session) busy: bool,
}
