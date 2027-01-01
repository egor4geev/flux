use crate::debug::model::for_agents::PendingValue;

/// Values written down for the model, each followed by its parts, until there is enough text. It
/// only says what to ask the debugger for: the window asks, and the variables the user sees stay as
/// they are.
pub(crate) struct ValueTree {
    pub(in crate::debug::model::for_agents) text: String,
    /// The text needs no more bytes than this.
    pub(in crate::debug::model::for_agents) enough: usize,
    /// The last is the next.
    pub(in crate::debug::model::for_agents) pending: Vec<PendingValue>,
    /// Methods, prototypes and the like that were passed by.
    pub(in crate::debug::model::for_agents) internal: usize,
}
