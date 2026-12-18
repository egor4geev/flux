use flux_git::HunkKind;
use gpui::Hsla;

use crate::editor::diagnostics::Severity;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor::ui::scrollbar) enum MarkKind {
    Problem(Severity),
    /// A find result; `active` — the current one (brighter).
    Match {
        active: bool,
    },
    Change(HunkKind),
    /// A host's block (a side of a diff): its background color.
    Block(Hsla),
}
