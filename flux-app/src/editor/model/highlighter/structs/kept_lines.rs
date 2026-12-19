use flux_syntax::HighlightSpan;

/// The highlighting of lines `first..first + spans.len()`, kept from a tree that went.
pub(in crate::editor::model::highlighter) struct KeptLines {
    pub(in crate::editor::model::highlighter) first: usize,
    pub(in crate::editor::model::highlighter) spans: Vec<Vec<HighlightSpan>>,
}
