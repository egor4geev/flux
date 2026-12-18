use std::sync::Weak;

use crate::model::syntax::PendingEdit;

/// The job handed out to the application.
pub(in crate::model::syntax) struct InFlight {
    /// Whether the job is alive: the reference is held by [`ParseJob`], then by [`ParseResult`].
    pub(in crate::model::syntax) token: Weak<()>,
    /// Text version in the snapshot.
    pub(in crate::model::syntax) version: u64,
    /// Edits made after the snapshot, to be replayed onto the job's result.
    pub(in crate::model::syntax) pending: Vec<PendingEdit>,
}
