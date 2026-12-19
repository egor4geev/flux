/// A mention at an end of a message (a chip above the bubble).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents) struct Mention<'a> {
    pub raw: &'a str,
    pub path: &'a str,
    pub lines: Option<(usize, usize)>,
}
