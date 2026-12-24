use std::path::PathBuf;

use flux_git::FileStatus;

/// What a preview is of: with another key it is made anew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui::commit::window) struct PreviewKey {
    pub(in crate::ui::commit::window) repo: usize,
    pub(in crate::ui::commit::window) path: PathBuf,
    /// Deleted and conflicted files are shown differently.
    pub(in crate::ui::commit::window) status: FileStatus,
    /// Against the text before the agent, not against HEAD.
    pub(in crate::ui::commit::window) before_agent: bool,
}
