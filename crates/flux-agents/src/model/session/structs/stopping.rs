use std::time::Instant;

use gpui::Task;

use crate::model::session::HeldSend;

/// A Stop under way: from the press to the end of the turn, by the agent itself or with its
/// process.
#[derive(Default)]
pub(in crate::model::session) struct Stopping {
    /// When the running turn was asked to stop. `None` once it is over.
    pub(in crate::model::session) asked: Option<Instant>,
    /// When the last stopped turn was over, until the next message: the process may still go because
    /// of that Stop.
    pub(in crate::model::session) ended: Option<Instant>,
    /// Ends the process when the turn outlives its time; then waits for the process to be gone.
    pub(in crate::model::session) wait: Option<Task<()>>,
    /// The old process is being ended: a new one of the same conversation waits for that.
    pub(in crate::model::session) killing: bool,
    pub(in crate::model::session) held: Vec<HeldSend>,
    pub(in crate::model::session) last_held: u64,
}
