use alacritty_terminal::tty::Pty;

use crate::model::transcript::Transcript;

/// A PTY whose output also goes to a transcript, if somebody wants one.
pub(in crate::services::terminal) struct TappedPty {
    pub(in crate::services::terminal) pty: Pty,
    pub(in crate::services::terminal) transcript: Option<Transcript>,
}
