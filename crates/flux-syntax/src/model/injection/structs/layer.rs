use std::sync::Arc;

use tree_sitter::Tree;

use crate::model::injection::Part;
use crate::model::language::Language;

/// An embedded document.
#[derive(Clone)]
pub(crate) struct Layer {
    pub(crate) language: Arc<Language>,
    /// 1 for a layer of the document, 2 for one inside it…
    pub(crate) depth: usize,
    /// The layer it is embedded in: an index in the list, always smaller than its own; `None` —
    /// the document.
    pub(in crate::model::injection) parent: Option<usize>,
    /// What the host's matches gave: one part, or one per match of a combined injection.
    pub(in crate::model::injection) parts: Vec<Part>,
    /// The pattern of a combined injection.
    pub(in crate::model::injection) combined: Option<usize>,
    /// `None` if its parse failed.
    pub(crate) tree: Option<Tree>,
    /// An edit touched its text since it was parsed.
    pub(in crate::model::injection) dirty: bool,
}
