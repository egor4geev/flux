//! What the window tells the empty editor and the start page.

use gpui::SharedString;

/// What the window knows about itself, for the empty editor.
pub struct StartScreen<'a> {
    /// Window message: file-opening errors, "Project: ~/…".
    pub notice: Option<&'a SharedString>,
    /// Files from the command line are still being read, so the screen is not shown.
    pub loading: bool,
}
