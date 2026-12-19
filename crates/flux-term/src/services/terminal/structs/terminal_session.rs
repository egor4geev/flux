#[cfg(unix)]
use std::os::fd::OwnedFd;
use std::sync::Arc;

use alacritty_terminal::event_loop::EventLoopSender;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;

use crate::services::terminal::{Listener, Shared};

/// A running terminal. Dropping it shuts the I/O thread down and hangs up the shell (SIGHUP).
pub struct Terminal {
    pub(in crate::services::terminal) term: Arc<FairMutex<Term<Listener>>>,
    pub(in crate::services::terminal) sender: EventLoopSender,
    pub(in crate::services::terminal) shared: Arc<Shared>,
    /// A duplicate of the controlling side of the PTY: asks for its foreground process group.
    #[cfg(unix)]
    pub(in crate::services::terminal) pty: OwnedFd,
    pub(in crate::services::terminal) shell_pid: u32,
}
