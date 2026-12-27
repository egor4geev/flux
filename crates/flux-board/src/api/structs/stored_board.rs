use crate::{BoardSource, Document, SavedBoardSummary};

/// A self-contained gallery entry. The optional preview is loaded separately.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredBoard {
    pub summary: SavedBoardSummary,
    pub source: BoardSource,
    pub document: Document,
}
