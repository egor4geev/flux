//! What a program printed as plain text, for whoever reads it without the screen: an agent that ran
//! it. The screen itself can't be read on from a place: its rows move, wrap anew and go.
//!
//! The text is taken where the PTY is read and only grows: a place in it stays good. What the
//! program writes over a line replaces the line until somebody has read it.

/// The structs, one per file.
mod structs {
    pub(super) mod plain_text;
    pub(super) mod record;
    pub(super) mod transcript;
}
/// The methods and trait implementations of the types above.
mod implementations {
    mod plain_text;
    mod record;
    mod transcript;
}

use structs::plain_text::PlainText;
use structs::record::Record;
pub use structs::transcript::Transcript;
