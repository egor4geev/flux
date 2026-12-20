use std::ops::Range;

/// A span of the parent's markup: the characters of its opening and its closing marks, which the
/// field hides (`**` and `**`; `[` and `](address)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub open: Range<usize>,
    pub close: Range<usize>,
}
