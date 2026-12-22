use tree_sitter::Query;

use crate::model::injection::PatternSettings;

/// A compiled injections query.
pub(crate) struct InjectionQuery {
    pub(in crate::model::injection) query: Query,
    pub(in crate::model::injection) content: u32,
    pub(in crate::model::injection) language: Option<u32>,
    pub(in crate::model::injection) patterns: Vec<PatternSettings>,
}
