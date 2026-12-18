use std::sync::mpsc::Sender;

use crate::services::runtime::Call;

/// Posts events into a plugin's own queue: the API's background work (a started request, the
/// plugin's server, a started program, a timer) tells the plugin about itself without the window.
/// Coalescing applies as to the window's events. False once the plugin's thread is gone.
#[derive(Clone)]
pub(crate) struct EventSender(pub(in crate::services::runtime) Sender<Call>);
