use crate::editor::model::markdown_preview::DocBlock;

// --- The document ---

/// A parsed document: one block per item of the preview's list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Doc {
    pub blocks: Vec<DocBlock>,
}
