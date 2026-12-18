//! Three-way merge of texts, without git: the merge tool shows a conflicted file as its three
//! versions — the common base, ours and theirs — and builds the result from them.
//!
//! Both sides are diffed against the base (the same line diff as the gutter, [`diff_lines`](crate::diff_lines)); a
//! change of one side that doesn't touch a change of the other goes in as it is, changes that
//! overlap or touch (adjacent lines, as git decides) form one region: a conflict, unless both sides
//! made the same change there.
//!
//! [`resolve_simple`] — the merge tool's magic wand — merges one conflict again at the level of
//! words: two edits of the same line that change different words come together.

/// The structs, one per file.
mod structs {
    pub(super) mod chunk;
    pub(super) mod region;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod region_merging;
    pub(super) mod result_text;
}

pub use crate::api::ChunkKind;
pub use implementations::region_merging::merge3;
pub use implementations::region_merging::resolve_simple;
pub use implementations::result_text::initial_result;
pub use implementations::result_text::lines;
pub use structs::chunk::Chunk;
use structs::region::Region;
