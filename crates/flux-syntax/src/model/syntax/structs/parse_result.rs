#[cfg(doc)]
use crate::model::syntax::Syntax;
use std::sync::Arc;

use tree_sitter::Tree;

use crate::model::injection::Layer;
use crate::services::stores::GrammarParser;

/// The job's result; pass it to [`Syntax::finish`].
pub struct ParseResult {
    pub(in crate::model::syntax) tree: Option<Tree>,
    pub(in crate::model::syntax) layers: Vec<Layer>,
    /// None when no parser could be made (the grammar didn't load).
    pub(in crate::model::syntax) parser: Option<GrammarParser>,
    pub(in crate::model::syntax) layer_parser: Option<GrammarParser>,
    /// The number of `\n` in the snapshot text.
    pub(in crate::model::syntax) newlines: usize,
    pub(in crate::model::syntax) token: Arc<()>,
    pub(in crate::model::syntax) version: u64,
}
