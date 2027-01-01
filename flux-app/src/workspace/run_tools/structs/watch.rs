use futures::channel::mpsc::Receiver;
use futures::stream::Fuse;
use gpui::Subscription;

/// Hears of the changes a call waits for; dropped with the call.
pub(in crate::workspace::run_tools) struct Watch {
    pub(in crate::workspace::run_tools) changes: Fuse<Receiver<()>>,
    /// What a program prints: none — only the panel is watched.
    pub(in crate::workspace::run_tools) printed: Option<Fuse<Receiver<()>>>,
    pub(in crate::workspace::run_tools) _subscription: Subscription,
}
