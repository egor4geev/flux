// --- Pure helpers ---

/// A piece of the user's message: text, or a file mention (`@src/a.rs#L3-9`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agents) enum Segment<'a> {
    Text(&'a str),
    Mention {
        raw: &'a str,
        path: &'a str,
        /// 1-based, inclusive.
        lines: Option<(usize, usize)>,
    },
}
