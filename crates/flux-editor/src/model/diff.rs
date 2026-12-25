//! The diff viewer's state and decisions without a window: the compared texts and their blocks, the
//! lines mapped between the sides, what is folded and which rows keep the sides level, the unified
//! text, a revision's text out of the repository, the sides' notes and labels, the changed words'
//! ranges.

/// The enums, one per file.
mod enums {
    pub(super) mod base;
    pub(super) mod picture_version;
    pub(super) mod revision_text;
    pub(super) mod right_state;
    pub(super) mod side;
    pub(super) mod spot;
    pub(super) mod unified_line;
}
/// The structs, one per file.
mod structs {
    pub(super) mod block_words;
    pub(super) mod compare;
    pub(super) mod diff_model;
    pub(super) mod fold;
    pub(super) mod levels;
    pub(super) mod reverted;
    pub(super) mod rows;
    pub(super) mod unified;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod block_mapping;
    pub(super) mod folding;
    pub(super) mod git_store;
    pub(super) mod level_rows;
    pub(super) mod live_blocks;
    pub(super) mod unified;
    pub(super) mod unified_text;
    pub(super) mod view_helpers;
}

pub use enums::base::Base;
pub use enums::picture_version::PictureVersion;
pub use enums::revision_text::RevisionText;
pub use enums::right_state::RightState;
pub use enums::side::Side;
pub use enums::spot::Spot;
pub use enums::unified_line::UnifiedLine;
pub use implementations::block_mapping::{block, compute_model, line_ranges, map_line, normalize};
pub use implementations::folding::{around, folds, open, still_folded, unified_folds};
pub use implementations::git_store::revision_text;
pub use implementations::level_rows::level;
pub use implementations::live_blocks::{moved, next_block, reverted, spot};
pub use implementations::unified_text::build_unified;
pub use implementations::view_helpers::{
    char_of_line, is_stash_pair, missing_note, short_label, word_ranges,
};
pub use structs::block_words::BlockWords;
pub use structs::compare::Compare;
pub use structs::diff_model::DiffModel;
pub use structs::fold::Fold;
pub use structs::levels::Levels;
pub use structs::reverted::Reverted;
pub use structs::rows::Rows;
pub use structs::unified::Unified;

pub use implementations::git_store::read_revision;
