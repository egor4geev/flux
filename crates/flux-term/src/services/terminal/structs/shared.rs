use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use alacritty_terminal::event_loop::EventLoopSender;
use futures::channel::mpsc::UnboundedSender;

use crate::api::{TermSize, TerminalEvent};
use crate::model::content::Palette;

/// State shared with the I/O thread through [`Listener`].
///
/// [`Listener`]: crate::services::terminal::Listener
pub(in crate::services::terminal) struct Shared {
    pub(in crate::services::terminal) events: UnboundedSender<TerminalEvent>,
    /// A Wakeup is in the channel and hasn't been received yet.
    pub(in crate::services::terminal) wakeup_pending: Arc<AtomicBool>,
    /// The event loop's input channel: answers to the program's queries go there.
    pub(in crate::services::terminal) sender: OnceLock<EventLoopSender>,
    pub(in crate::services::terminal) palette: Mutex<Palette>,
    pub(in crate::services::terminal) size: Mutex<TermSize>,
    /// The exit code, between ChildExit and Exit.
    pub(in crate::services::terminal) exit_code: Mutex<Option<i32>>,
    /// The program's process, the leader of its group; none — a display without a program.
    pub(in crate::services::terminal) program: OnceLock<u32>,
    /// It was asked to end: what it started and leaves behind isn't wanted either.
    pub(in crate::services::terminal) stopped: AtomicBool,
    /// The program has ended: its process id may be someone else's now.
    pub(in crate::services::terminal) ended: AtomicBool,
}
