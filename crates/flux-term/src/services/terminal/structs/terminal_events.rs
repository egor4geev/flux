use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use futures::channel::mpsc::UnboundedReceiver;

use crate::api::TerminalEvent;

/// The events of a terminal. Receiving a [`TerminalEvent::Wakeup`] re-arms it: until then, new
/// output doesn't queue another one, so a flood of output costs the UI one redraw per frame it
/// manages, not one per read.
pub struct TerminalEvents {
    pub(in crate::services::terminal) receiver: UnboundedReceiver<TerminalEvent>,
    pub(in crate::services::terminal) wakeup_pending: Arc<AtomicBool>,
}
