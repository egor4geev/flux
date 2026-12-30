// --- Pure helpers ---

/// A piece of the user's message: text, a block of code, or a file
/// mention (`@src/a.rs#L3-9`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Segment<'a> {
    Text(&'a str),
    /// Without the lines of its fence.
    Code(&'a str),
    Mention {
        raw: &'a str,
        path: &'a str,
        /// 1-based, inclusive.
        lines: Option<(usize, usize)>,
    },
}
