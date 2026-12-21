//! The diff viewer's state and decisions without a window: the compared texts and their blocks, the
//! lines mapped between the sides, the unified text, a revision's text out of the repository, the
//! sides' notes and labels, the changed words' ranges.

/// The enums, one per file.
mod enums {
    pub(super) mod base;
    pub(super) mod revision_text;
    pub(super) mod right_state;
    pub(super) mod side;
    pub(super) mod unified_line;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block_words;
    pub(super) mod compare;
    pub(super) mod diff_model;
    pub(super) mod reverted;
    pub(super) mod unified;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block_mapping;
    pub(super) mod git_store;
    pub(super) mod unified;
    pub(super) mod unified_text;
    pub(super) mod view_helpers;
}

pub(in crate::editor) use enums::base::Base;
pub(in crate::editor) use enums::revision_text::RevisionText;
pub(in crate::editor) use enums::right_state::RightState;
pub(in crate::editor) use enums::side::Side;
pub(in crate::editor) use enums::unified_line::UnifiedLine;
pub(in crate::editor) use implementations::block_mapping::{
    block, compute_model, follow, line_ranges, map_line, normalize,
};
pub(in crate::editor) use implementations::git_store::revision_text;
pub(in crate::editor) use implementations::unified_text::build_unified;
pub(in crate::editor) use implementations::view_helpers::{
    char_of_line, is_stash_pair, missing_note, short_label, word_ranges,
};
pub(in crate::editor) use structs::block_words::BlockWords;
pub(in crate::editor) use structs::compare::Compare;
pub(in crate::editor) use structs::diff_model::DiffModel;
pub(in crate::editor) use structs::reverted::Reverted;
pub(in crate::editor) use structs::unified::Unified;

pub(in crate::editor) use implementations::git_store::read_revision;
