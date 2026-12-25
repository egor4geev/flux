//! What the comparison asks of the workspace.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum CompareEvent {
    /// The working copy of a file: the workspace answers with `CompareDialog::show_working`.
    Working(PathBuf),
}
