use std::path::PathBuf;

use crate::project::ui::new_project::FirstTask;

/// A project whose files are on the disk, to be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CreatedProject {
    pub(crate) root: PathBuf,
    /// The file to open with it.
    pub(crate) entry: Option<PathBuf>,
    /// What the user may do next: the preset's commands on one line, or a sentence.
    pub(crate) next: Option<String>,
    pub(crate) task: Option<FirstTask>,
}
