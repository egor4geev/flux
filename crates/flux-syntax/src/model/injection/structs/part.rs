use std::ops::Range;

/// One match of an injection.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::model::injection) struct Part {
    /// From the first to the last byte of the match's captured nodes: an edit there may change
    /// the injection (the fence's language, a `lang` attribute) even outside its text.
    pub(in crate::model::injection) extent: Range<usize>,
    /// From the start of the first content node to the end of the last one: the host's captures
    /// within it are the embedded text's, and give way to its own highlighting.
    pub(in crate::model::injection) content: Range<usize>,
    /// The text of the embedded document: the content nodes, without their children unless they
    /// are included, within the host's own ranges.
    pub(in crate::model::injection) ranges: Vec<tree_sitter::Range>,
}
