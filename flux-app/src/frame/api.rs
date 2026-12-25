//! What the window hands the frame to draw the start screen.

/// The structs, one per file.
mod structs {
    pub(super) mod start_screen;
}

pub(crate) use structs::start_screen::{NewFile, StartScreen};
