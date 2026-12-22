//! Projects to reopen at launch.

use std::path::PathBuf;

/// The project windows that are open (while Flux runs) or were open when it quit: a launch without
/// a project opens them again.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenProjects {
    /// Front to back.
    pub roots: Vec<PathBuf>,
    /// The window in front, which takes the keyboard.
    pub active: Option<PathBuf>,
}
