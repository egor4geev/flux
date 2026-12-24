use flux_git::Hunk;

use crate::model::transcript::PatchLine;

/// One change of a file with a few lines around it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::ui::turns::review) struct ReviewHunk {
    pub(in crate::ui::turns::review) hunk: Hunk,
    pub(in crate::ui::turns::review) lines: Vec<PatchLine>,
}
