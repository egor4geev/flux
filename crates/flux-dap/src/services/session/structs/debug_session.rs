use super::super::{Control, Order};
use std::sync::{Arc, mpsc::Sender};
/// The nonblocking handle to a debugger and all its child sessions.
pub struct DebugSession {
    pub(in crate::services::session) commands: Sender<Order>,
    pub(in crate::services::session) control: Arc<Control>,
}
