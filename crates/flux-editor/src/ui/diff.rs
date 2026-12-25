//! The diff viewer: a tab with a file's HEAD version and its working copy.
//!
//! - **Side by side**: HEAD on the left (read-only: selectable, copyable), the working copy on the
//!   right — the file's own editor, the one of its tab if it has one, so edits made here are edits
//!   of the file. The sides stand level: where one has no lines of a block, it has empty rows with a
//!   hatch (`level`, as the gaps of the editor's rows), so both scroll as one. In the strip between
//!   them, at a block's first row, a button takes the block back (the HEAD lines go into the working
//!   copy, one undo step) and a checkbox includes it into the commit (a partial commit).
//! - **Unified**: one read-only text — unchanged lines once, the HEAD lines of a block, then its new
//!   lines — with the line numbers of both versions in its own gutter; the buttons are over the
//!   text. The choice between the two is for every diff, until Flux is closed.
//!
//! What the old text had is red, what the new one has is green, the changed words are stronger.
//! Unchanged lines far from the blocks are folded into a bar, "7 unchanged lines": a click shows
//! them, and so does the caret that goes there. F7 / ⇧F7 go to the next / previous difference,
//! around; ⌘↓ opens the file at the cursor; ⌥⌘Z takes the whole file back.
//!
//! The viewer diffs the texts itself, in the background, whenever the working copy changes or HEAD
//! moves (the git hub reports it): with the same algorithm and the same line endings as the gutter
//! and the commit, so a block here is the block the commit checkboxes know. Until the new diff is
//! there, the blocks move with the text (`moved`), and the left text changes together with them.
//!
//! Long lines wrap; a line of a block that takes fewer rows than the one beside it gets empty ones in
//! its color, so that each pair of them starts on one row.
//!
//! **A frame**: `render_rows` comes first and knows how wide the texts are: it wraps their lines
//! (`wrap_texts`), gives the editors the gaps and the folds of their rows (`lay_rows`) and hands them
//! their colors ([`Decorations`]). The leading side is laid out, `render_link` puts the other one at
//! the same place, and `render_overlay` — the bars, the buttons — comes last, where the texts are in
//! this very frame. The file's editor may be in sight in its own tab too: its scroll, rows and colors
//! are of each view apart (`element::Shown`).
//!
//! **Comparisons** ([`DiffView::compare`]) show a file at two revisions (Compare with Current, the
//! files of a stash), or at a revision and the working copy (Show Diff with Working Tree): the
//! revisions are read once, when the tab opens; a working copy side is the file's editor, as in the
//! HEAD diff, and its blocks can be reverted to the revision's; commit checkboxes are only in the
//! HEAD diff.
//!
//! **Pictures** (`pictures`) have no lines to compare: both versions are shown side by side, each with
//! its size and a zoom of its own.
//!
//! **Before Claude** ([`DiffSide::Text`], part 9.2): a file of a Claude changelist in the commit
//! window against its text before Claude's first change in the session — a text the session kept,
//! no revision; its blocks can be reverted like a revision's.
//!
//! **Claude's proposals** ([`DiffView::proposal`], stage 9): an edit Claude asks permission for — the
//! file as it is on the left, the proposed text on the right in an editor of its own (editable,
//! never saved: the answer carries it). A block's button puts the file's lines back on the right,
//! which rejects that change; a banner accepts (⌘↵) or rejects the proposal, and the tab closes once
//! the question is answered here, in the chat, or withdrawn.
//!
//! **Plugins' proposals** ([`DiffView::plugin_proposal`], part 8.2): the same view for a plugin's
//! `review.propose`; the answer goes out as [`PluginProposalAnswer`] (`crate::plugins::review` writes
//! an accepted text when the plugin asked it to, and tells the plugin).

/// The enums, one per file.
mod enums {
    pub(super) mod proposal_owner;
}
/// The structs, one per file.
mod structs {
    pub(super) mod decorations;
    pub(super) mod decorations_paint;
    pub(super) mod diff_view;
    pub(super) mod picture_side;
    pub(super) mod pictures;
    pub(super) mod proposal;
    pub(super) mod unified_by_choice;
    pub(super) mod unified_gutter;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod blocks;
    pub(super) mod colors;
    pub(super) mod contents;
    pub(super) mod decoration_painting;
    pub(super) mod decorations_paint;
    pub(super) mod diff_keys;
    pub(super) mod diff_view;
    pub(super) mod leveling;
    pub(super) mod navigation;
    pub(super) mod overlay;
    pub(super) mod pictures;
    pub(super) mod proposals;
    pub(super) mod sides;
    pub(super) mod toolbar;
    pub(super) mod unified_by_choice;
    pub(super) mod unified_gutter;
    pub(super) mod unified_view;
    pub(super) mod view_helpers;
}

pub use implementations::decoration_painting::prepaint_decorations;
pub use implementations::diff_keys::AcceptProposal;
pub use implementations::diff_keys::JumpToSource;
pub use implementations::diff_keys::NextDifference;
pub use implementations::diff_keys::PreviousDifference;
pub use implementations::diff_keys::RejectProposal;
pub use implementations::diff_keys::RevertChange;
pub use implementations::diff_keys::RollbackFile;
pub use implementations::diff_keys::ToggleUnified;
pub use implementations::diff_keys::init;
pub use structs::decorations::Decorations;
pub use structs::decorations_paint::DecorationsPaint;
pub use structs::diff_view::DiffView;

use enums::proposal_owner::ProposalOwner;
use implementations::leveling::hatch;
use implementations::overlay::{LANE, MIDDLE};
use implementations::view_helpers::{cursor_line, replace_text};
use structs::picture_side::PictureSide;
use structs::pictures::Pictures;
use structs::proposal::Proposal;
use structs::unified_by_choice::UnifiedByChoice;
use structs::unified_gutter::UnifiedGutter;

use crate::repository::GitStore;

pub use crate::api::{DiffSide, DiffViewEvent, PluginProposal, PluginProposalAnswer};
