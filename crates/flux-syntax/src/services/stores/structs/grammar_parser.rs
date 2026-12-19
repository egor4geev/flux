use tree_sitter::Parser;

use crate::services::stores::StoreCount;

/// A parser and the count of its store, if it has one: they live and travel together.
#[derive(Default)]
pub(crate) struct GrammarParser {
    pub(in crate::services::stores) parser: Parser,
    pub(in crate::services::stores) store: Option<StoreCount>,
}
