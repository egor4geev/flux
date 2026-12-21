#[cfg(doc)]
use flux_platform::memory;

#[cfg(doc)]
use crate::app::services::memory_report::report::AppFacts;

/// What the heap's data is: in use, and the holders worth counting the heap profile of release
/// 0.9.0 found (the decoded pictures come from [`AppFacts::images`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeapFacts {
    /// Allocated and not freed ([`memory::heap_in_use`]): without the heap's free room.
    pub in_use: u64,
    /// tree-sitter's syntax trees, parsers and queries; `None` when not counted.
    pub syntax_trees: Option<u64>,
}
