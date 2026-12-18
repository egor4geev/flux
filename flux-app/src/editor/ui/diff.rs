//! The diff viewer: a tab with a file's HEAD version and its working copy, as the diff of JetBrains
//! IDEs.
//!
//! - **Side by side**: HEAD on the left (read-only: selectable, copyable), the working copy on the
//!   right — the file's own editor, the one of its tab if it has one, so edits made here are edits
//!   of the file. The two scroll together, line by line through the changed blocks. Between them, a
//!   strip joins each block on the left to its block on the right; on each block, an arrow reverts it
//!   (the HEAD lines go back into the working copy, one undo step) and a checkbox includes it into
//!   the commit (a partial commit, as the checkboxes of JetBrains' diff).
//! - **Unified**: one read-only text — unchanged lines once, the HEAD lines of a block, then its new
//!   lines — with the line numbers of both versions in its own gutter.
//!
//! Blocks are colored by kind (added green, modified blue, deleted gray), the changed words of a
//! modified block stronger; where a side has no lines of a block, a thin line marks the place. F7 /
//! ⇧F7 go to the next / previous difference, F4 opens the file at the cursor.
//!
//! The viewer diffs the texts itself, in the background, whenever the working copy changes or HEAD
//! moves (the git hub reports it): with the same algorithm and the same line endings as the gutter
//! and the commit, so a block here is the block the commit checkboxes know.
//!
//! **Comparisons** ([`DiffView::compare`]) show a file at two revisions (Compare with Current, the
//! files of a stash), or at a revision and the working copy (Show Diff with Working Tree): the
//! revisions are read once, when the tab opens; a working copy side is the file's editor, as in the
//! HEAD diff, and its blocks can be reverted to the revision's; commit checkboxes are only in the
//! HEAD diff. The editors draw the
//! colors: before each frame the viewer hands each of them its [`Decorations`]
//! (`Editor::frame_decorations`), which the element takes; the same editor shown in its own tab gets
//! none.
//!
//! **Before Claude** ([`DiffSide::Text`], part 9.2): a file of a Claude changelist in the commit
//! window against its text before Claude's first change in the session — a text the session kept,
//! no revision; its blocks can be reverted like a revision's.
//!
//! **Claude's proposals** ([`DiffView::proposal`], stage 9): an edit Claude asks permission for — the
//! file as it is on the left, the proposed text on the right in an editor of its own (editable,
//! never saved: the answer carries it). A block's arrow puts the file's lines back on the right,
//! which rejects that change; a banner accepts (⌘↵) or rejects the proposal, and the tab closes once
//! the question is answered here, in the chat, or withdrawn.
//!
//! **Plugins' proposals** ([`DiffView::plugin_proposal`], part 8.2): the same view for a plugin's
//! `review.propose`; the answer goes out as [`PluginProposalAnswer`] (`crate::plugins::review` writes
//! an accepted text when the plugin asked it to, and tells the plugin).

/// The enums, one per file.
mod enums {
    pub(super) mod base;
    pub(super) mod proposal_owner;
    pub(super) mod revision_text;
    pub(super) mod right_state;
    pub(super) mod side;
    pub(super) mod unified_line;
}
/// The structs, one per file.
mod structs {
    pub(super) mod band_geometry;
    pub(super) mod block_words;
    pub(super) mod compare;
    pub(super) mod decorations;
    pub(super) mod decorations_paint;
    pub(super) mod diff_model;
    pub(super) mod diff_view;
    pub(super) mod proposal;
    pub(super) mod reverted;
    pub(super) mod unified;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod band_geometry;
    pub(super) mod band_painting;
    pub(super) mod block_mapping;
    pub(super) mod decoration_painting;
    pub(super) mod decorations_paint;
    pub(super) mod diff_keys;
    pub(super) mod diff_view;
    pub(super) mod git_store;
    pub(super) mod unified;
    pub(super) mod unified_text;
    pub(super) mod view_helpers;
}

pub use implementations::decoration_painting::prepaint_decorations;
pub use implementations::diff_keys::AcceptProposal;
pub use implementations::diff_keys::JumpToSource;
pub use implementations::diff_keys::NextDifference;
pub use implementations::diff_keys::PreviousDifference;
pub use implementations::diff_keys::RejectProposal;
pub use implementations::diff_keys::RevertChange;
pub use implementations::diff_keys::ToggleUnified;
pub use implementations::diff_keys::init;
pub use structs::decorations::Decorations;
pub use structs::decorations_paint::DecorationsPaint;
pub use structs::diff_view::DiffView;

use enums::base::Base;
use enums::proposal_owner::ProposalOwner;
use enums::revision_text::RevisionText;
use enums::right_state::RightState;
use enums::side::Side;
use enums::unified_line::UnifiedLine;
use implementations::band_painting::{paint_band, unified_gutter};
use implementations::block_mapping::{
    block, compute_model, follow, line_ranges, map_line, normalize,
};
use implementations::diff_view::DIVIDER_BUTTON;
use implementations::git_store::revision_text;
use implementations::unified_text::build_unified;
use implementations::view_helpers::{
    block_colors, canonical, char_of_line, cursor_line, faded, is_stash_pair, max_scroll,
    missing_note, move_cursor, note, replace_text, set_scroll, short_label, word_ranges,
};
use structs::band_geometry::BandGeometry;
use structs::block_words::BlockWords;
use structs::compare::Compare;
use structs::diff_model::DiffModel;
use structs::proposal::Proposal;
use structs::reverted::Reverted;
use structs::unified::Unified;

pub(crate) use crate::editor::api::{
    DiffSide, DiffViewEvent, PluginProposal, PluginProposalAnswer,
};
