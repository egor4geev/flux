use super::super::Control;
use crate::DebugCommand;
use std::sync::{Arc, mpsc::Sender};
/// The nonblocking handle to a debugger and all its child sessions.
pub struct DebugSession {
    pub(in crate::services::session) commands: Sender<DebugCommand>,
    pub(in crate::services::session) control: Arc<Control>,
}
