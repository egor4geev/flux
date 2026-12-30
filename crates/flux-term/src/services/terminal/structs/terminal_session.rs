#[cfg(unix)]
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex};

use alacritty_terminal::event_loop::EventLoopSender;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::Processor;

use crate::services::terminal::{Listener, Shared};

/// A running terminal. Dropping it shuts the I/O thread down and hangs up the shell (SIGHUP).
/// Or a screen without a program ([`Terminal::display`]): text is given to it instead.
pub struct Terminal {
    pub(in crate::services::terminal) term: Arc<FairMutex<Term<Listener>>>,
    /// The way to the I/O thread; none on a display.
    pub(in crate::services::terminal) sender: Option<EventLoopSender>,
    pub(in crate::services::terminal) shared: Arc<Shared>,
    /// A duplicate of the controlling side of the PTY: asks for its foreground process group.
    #[cfg(unix)]
    pub(in crate::services::terminal) pty: Option<OwnedFd>,
    /// 0 on a display.
    pub(in crate::services::terminal) shell_pid: u32,
    /// Reads the text given to a display; a program's output is parsed on the I/O thread.
    pub(in crate::services::terminal) parser: Mutex<Processor>,
}
