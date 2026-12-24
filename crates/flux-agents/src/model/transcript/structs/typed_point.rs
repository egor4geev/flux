/// How far an answer has been typed out: a block of its Markdown and a byte in the block's text
/// (its spans, its cells in a row). The blocks before it are whole.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TypedPoint {
    pub(crate) block: usize,
    pub(crate) byte: usize,
}
