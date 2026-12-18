use std::ops::Range;

/// A changed block: the `old` lines of the base were replaced by the `new` lines of the current
/// text (zero-based line numbers, half-open). An insertion has an empty `old` — `old.start` is the
/// base line before which the lines were added; a deletion has an empty `new` — `new.start` is the
/// current line before which the lines were removed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hunk {
    pub old: Range<u32>,
    pub new: Range<u32>,
}
