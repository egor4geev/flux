use super::super::Control;
use crate::DebugEvent;
use std::sync::Arc;
use std::sync::mpsc::SyncSender;
/// Progress and cooperative cancellation for the launch callback.
pub struct Preparing {
    pub(in crate::services::session) control: Arc<Control>,
    pub(in crate::services::session) events: SyncSender<DebugEvent>,
}
