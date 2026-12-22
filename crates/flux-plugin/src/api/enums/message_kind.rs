//! What an instance tells its window.

use crate::api::HostCall;

#[derive(Debug)]
pub enum MessageKind {
    /// `activate` returned: the plugin runs.
    Started,
    /// A call of the plugin that needs the window.
    Call(HostCall),
    /// The plugin stopped by itself: a trap, the time or memory limit, a failed start. The
    /// instance is gone. `error` is a line for a notification; `details` the whole story (the
    /// backtrace, the build output).
    Stopped { error: String, details: String },
    /// New lines in the plugin's log.
    Logged,
}
