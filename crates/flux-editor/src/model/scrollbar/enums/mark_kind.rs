use flux_git::HunkKind;
use gpui::Hsla;

use crate::diagnostics::Severity;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkKind {
    Problem(Severity),
    /// A find result; `active` — the current one (brighter).
    Match {
        active: bool,
    },
    Change(HunkKind),
    /// A host's block (a side of a diff): its background color.
    Block(Hsla),
}
