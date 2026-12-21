use std::ops::Range;

/// Active tabstop navigation after accepting a snippet with multiple stops (`$1` → `$2` → `$0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetSession {
    /// Range of the currently active tabstop (for the primary cursor), in document character
    /// coordinates. Leaving this range ends the session so Tab resumes normal indentation.
    pub(in crate::model::completion) active: Range<usize>,
    /// Remaining tab stops in visit order (`$2`, …, `$0`), each holding one range per cursor that
    /// received the snippet.
    pub(in crate::model::completion) remaining: Vec<Vec<Range<usize>>>,
    /// Primary cursor index within each entry of `remaining`.
    pub(in crate::model::completion) primary_index: usize,
}
