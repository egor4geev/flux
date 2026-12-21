//! The report itself: its facts, gathering them on the UI thread and on a background thread,
//! its names and numbers, its text.

/// The enums, one per file.
mod enums {
    pub(super) mod owner_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod app_facts;
    pub(super) mod child_group;
    pub(super) mod grammar_line;
    pub(super) mod graphics_line;
    pub(super) mod heap_facts;
    pub(super) mod memory_report;
    pub(super) mod owner;
    pub(super) mod tree_facts;
    pub(super) mod window_facts;
    pub(super) mod window_graphics;
}
/// The code: the windows' graphics in all, the report's text, gathering the facts, the
/// report's names and numbers.
mod implementations {
    pub(super) mod gathering;
    pub(super) mod image_caches;
    pub(super) mod labels;
    mod memory_report;
    mod window_graphics;
}

pub use enums::owner_kind::OwnerKind;
#[cfg(doc)]
pub use implementations::gathering::app_facts;
#[cfg(test)]
use implementations::gathering::attribute;
#[cfg(doc)]
pub use implementations::gathering::build;
#[cfg(test)]
use implementations::gathering::grammar_lines;
pub use implementations::gathering::report;
pub use implementations::labels::graphics_detail;
pub use implementations::labels::graphics_lines;
pub use implementations::labels::image_cache_name;
pub use implementations::labels::kind_name;
pub(super) use implementations::labels::megabytes;
pub use implementations::labels::purpose_name;
pub use structs::app_facts::AppFacts;
pub use structs::child_group::ChildGroup;
pub use structs::grammar_line::GrammarLine;
pub use structs::graphics_line::GraphicsLine;
pub use structs::heap_facts::HeapFacts;
pub use structs::memory_report::MemoryReport;
pub use structs::owner::Owner;
pub use structs::tree_facts::TreeFacts;
pub use structs::window_facts::WindowFacts;
pub use structs::window_graphics::WindowGraphics;
