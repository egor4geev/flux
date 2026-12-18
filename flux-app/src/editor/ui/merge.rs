//! The merge tool: a tab with a conflicted file's three versions, as the merge window of JetBrains
//! IDEs — ours on the left and theirs on the right (read-only), the result in the middle
//! (editable).
//!
//! - **Blocks.** Both sides are merged against the base (`flux_git::merge3`): a change of one side
//!   that doesn't touch the other's goes into the result from the start (it is shown resolved, in a
//!   quiet color); changes that overlap are a conflict (red), and the result keeps the base lines
//!   there. Each block follows its lines in the result while the user types (the editor records its
//!   edits for us: `Editor::recorded_changes`), so the blocks stay where they are.
//! - **Taking sides.** On the strips between the panes each conflict gets an arrow that takes its
//!   left or right side into the result and a cross that ignores that side; taking both puts the
//!   second after the first. A conflict is resolved when both sides are taken or ignored. Undo and
//!   redo in the result are recognized: a block whose text goes back to the base (or to a side) gets
//!   that state back.
//! - **Keys** (context "MergeView", as in JetBrains IDEs): F7 / ⇧F7 — the next / previous conflict,
//!   ⌃⌘→ / ⌃⌘← — resolve the conflict at the cursor with its left / right side, ⌘↵ — Apply, F4 — the
//!   file in its own tab. The three panes scroll together through the blocks; the one the user
//!   scrolls leads.
//! - **Finishing.** Apply writes the result (with the file's line endings) and marks the file
//!   resolved (`git add`); with conflicts left it asks first. Accept Left / Accept Right take a whole
//!   side. A file one side deleted, or a binary one, gets only those two. When the file stops being
//!   conflicted from outside (a terminal, the Conflicts dialog), the tab closes.
//!
//! The editors draw the colors: before each frame the tool hands each of them its
//! [`Decorations`] (`Editor::frame_decorations`), as the diff viewer does.
//!
//! [`Decorations`]: crate::editor::diff_view::Decorations

/// The enums, one per file.
mod enums {
    pub(super) mod pane;
    pub(super) mod side;
    pub(super) mod state;
    pub(super) mod take;
}
/// The structs, one per file.
mod structs {
    pub(super) mod band;
    pub(super) mod block;
    pub(super) mod flash;
    pub(super) mod merge_model;
    pub(super) mod merge_view;
    pub(super) mod panes;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod band;
    pub(super) mod band_painting;
    pub(super) mod block;
    pub(super) mod captions;
    pub(super) mod flash;
    pub(super) mod flash_wakeup;
    pub(super) mod merge_colors;
    pub(super) mod merge_keys;
    pub(super) mod merge_lines;
    pub(super) mod merge_model;
    pub(super) mod merge_view;
    pub(super) mod panes;
    pub(super) mod side;
    pub(super) mod view_helpers;
}

pub(crate) use enums::pane::Pane;
pub(crate) use enums::side::Side;
pub(crate) use enums::take::Take;
pub(crate) use implementations::captions::captions;
pub(crate) use implementations::captions::one_sided;
pub use implementations::merge_keys::AcceptLeftChange;
pub use implementations::merge_keys::AcceptRightChange;
pub use implementations::merge_keys::ApplyResult;
pub use implementations::merge_keys::JumpToSource;
pub use implementations::merge_keys::NextConflict;
pub use implementations::merge_keys::PreviousConflict;
pub use implementations::merge_keys::ResolveSimpleConflicts;
pub use implementations::merge_keys::init;
pub(crate) use structs::block::Block;
pub(crate) use structs::merge_model::MergeModel;
pub use structs::merge_view::MergeView;

use enums::state::State;
use implementations::band_painting::{button_top, paint_band, strip_button};
use implementations::flash::FLASH_HOLD;
use implementations::flash_wakeup::wake_after_hold;
use implementations::merge_colors::{band_color, block_colors, glide_color, side_pending};
use implementations::merge_lines::{
    block_text, char_of_line, end_line, follow, join, line_count, line_ranges, start_line, touches,
};
use implementations::merge_view::STRIP_BUTTON;
use implementations::view_helpers::{
    LineSpans, WORD_DIFF_MAX_LINES, canonical, cursor_line, file_text, line_spans, max_scroll,
    set_scroll, simple_merge, word_ranges,
};
use structs::band::Band;
use structs::flash::Flash;
use structs::panes::Panes;

pub(crate) use crate::editor::api::MergeViewEvent;
