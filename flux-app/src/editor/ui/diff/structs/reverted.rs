use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use flux_core::Rope;
use flux_git::HunkKind;

use crate::editor::ui::diff::DiffModel;

/// A block just reverted (its arrow, ⌃⌘→): instead of its color snapping off when the diff comes
/// back, it fades out ([`motion::FADE`]) — on the HEAD lines, on the lines put back into the working
/// copy, and on the band between them. The next edit of the working copy ends it.
///
/// [`motion::FADE`]: crate::base::motion::FADE
pub(in crate::editor::ui::diff) struct Reverted {
    /// The model the block is in, and its index there: until the diff comes back, that model still
    /// has the block — the fade draws it instead.
    pub(in crate::editor::ui::diff) model: Rc<DiffModel>,
    pub(in crate::editor::ui::diff) index: usize,
    pub(in crate::editor::ui::diff) kind: HunkKind,
    /// The block's lines after the revert: HEAD's, and the same lines in the working copy.
    pub(in crate::editor::ui::diff) old: Range<u32>,
    pub(in crate::editor::ui::diff) new: Range<u32>,
    /// The working copy right after the revert: another text is a later edit.
    pub(in crate::editor::ui::diff) text: Rope,
    pub(in crate::editor::ui::diff) since: Instant,
}
