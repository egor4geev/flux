use flux_syntax::HighlightSpan;

/// The highlighting of lines `first..first + spans.len()`, kept from a tree that went.
pub(in crate::model::highlighter) struct KeptLines {
    pub(in crate::model::highlighter) first: usize,
    pub(in crate::model::highlighter) spans: Vec<Vec<HighlightSpan>>,
}
