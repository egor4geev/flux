use crate::DebugEvent;
use futures::channel::mpsc::Sender;
use std::time::Instant;
pub(in crate::services::session) struct Batch {
    pub(in crate::services::session) tx: Sender<Vec<DebugEvent>>,
    pub(in crate::services::session) events: Vec<DebugEvent>,
    pub(in crate::services::session) sent: Instant,
    pub(in crate::services::session) bytes: usize,
    pub(in crate::services::session) dropped: bool,
    pub(in crate::services::session) urgent: bool,
}
