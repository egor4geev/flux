//! The project and window data shown on the start screen.

use std::path::{Path, PathBuf};

use gpui::SharedString;

/// What the window knows about itself, for the start screen.
pub struct StartScreen<'a> {
    pub root: Option<&'a Path>,
    /// The project's git branch.
    pub branch: Option<&'a str>,
    /// Recent projects, most recent first (the current one is among them too).
    pub recent: &'a [PathBuf],
    /// Window message: file-opening errors, "Project: ~/…".
    pub notice: Option<&'a SharedString>,
    /// Files from the command line are still being read, so the screen is not shown.
    pub loading: bool,
}
