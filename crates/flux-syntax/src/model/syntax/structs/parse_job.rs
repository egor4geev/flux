use std::sync::Arc;

use flux_core::Rope;
use tree_sitter::Tree;

use crate::model::injection::Injector;
use crate::model::language::Language;
use crate::services::stores::GrammarParser;

/// A parse of a text snapshot. `Send + 'static`: can be handed to a background thread.
pub struct ParseJob {
    pub(in crate::model::syntax) language: Arc<Language>,
    pub(in crate::model::syntax) text: Rope,
    /// The edited tree for incremental parsing.
    pub(in crate::model::syntax) old_tree: Option<Tree>,
    /// A parser carrying the state of an interrupted parse, if there was one.
    pub(in crate::model::syntax) parser: Option<GrammarParser>,
    pub(in crate::model::syntax) newlines: Option<usize>,
    pub(in crate::model::syntax) token: Arc<()>,
    pub(in crate::model::syntax) version: u64,
    /// The document's new tree, once parsed: then the embedded documents are.
    pub(in crate::model::syntax) tree: Option<Tree>,
    /// Boxed: the job comes back in `Err` from a parse within a budget.
    pub(in crate::model::syntax) injector: Box<Injector>,
}
