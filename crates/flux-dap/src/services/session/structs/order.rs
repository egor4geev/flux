use futures::channel::oneshot::Sender;

use crate::api::{DebugCommand, DebugEvent};

/// A command on its way to the session's thread.
pub(in crate::services::session) struct Order {
    pub(in crate::services::session) command: DebugCommand,
    /// Who gets the answer instead of the session's events; none — it comes among them.
    pub(in crate::services::session) reply: Option<Sender<DebugEvent>>,
}
