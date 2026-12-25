//! The merge tool: a big window over the workspace with a conflicted file's three versions — ours on the left and theirs
//! on the right (read-only), the result in the middle (editable).
//!
//! - **Blocks.** Both sides are merged against the base (`flux_git::merge3`). Where both changed the same lines, each in
//!   its own way, is a conflict (red); a change of one side is a block too (accent). The result keeps the base lines of a
//!   block until it is decided; what both sides did alike is there from the start. A decided block is green, a side left
//!   out has no color and is half as bright. Each block follows its lines in the result while the user types (the editor
//!   records its edits for us: `Editor::recorded_changes`).
//! - **Decisions.** On the strips between the panes each side of a block has an arrow that takes it into the result and a
//!   cross that leaves it out; taking both puts the second after the first. Text typed into a block is a decision as well.
//!   Undo and redo in the result are recognized: a block whose text goes back to the base (or to a side) gets that state
//!   back. "Resolve Simple" takes the changes of one side, and merges the conflicts whose sides changed different words.
//! - **Level.** The panes stand level as the sides of the diff do (`ui::diff`): a block takes as many rows as its longest
//!   side, the others have empty rows there (`model::merge::level`). The pane that scrolls leads; `render_link` puts the
//!   other two at the same place in the same frame, and `render_overlay` draws the buttons where the texts are.
//! - **Keys** (context "MergeView"): F7 / ⇧F7 — the next / previous block that waits, around; ⌃⌘→ / ⌃⌘← — take the left /
//!   right side of the current one, once more — leave the other side out and go on; ⌘↵ — Apply; F4 — the file in its own
//!   tab; ⎋ closes, after a question when something was decided.
//! - **Finishing.** Apply writes the result (with the file's line endings) and marks the file resolved (`git add`); with
//!   blocks left it asks first, and so it does when the file changed on disk meanwhile. A file one side deleted, or a
//!   binary one, can only be taken whole. When the file stops being conflicted from outside (a terminal), the window closes.
//!
//! The editors draw the colors: before each frame the tool hands each of them its [`Decorations`].
//!
//! [`Decorations`]: crate::diff_view::Decorations

/// The enums, one per file.
mod enums {
    pub(super) mod state;
}
/// The structs, one per file.
mod structs {
    pub(super) mod columns;
    pub(super) mod flash;
    pub(super) mod merge_view;
    pub(super) mod panes;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod chrome;
    mod columns;
    mod decisions;
    mod finishing;
    pub(super) mod flash;
    pub(super) mod flash_wakeup;
    mod leveling;
    mod loading;
    pub(super) mod merge_colors;
    pub(super) mod merge_keys;
    mod merge_view;
    mod navigation;
    mod overlay;
    mod panes;
    mod texts;
}

pub use implementations::merge_keys::AcceptLeftChange;
pub use implementations::merge_keys::AcceptRightChange;
pub use implementations::merge_keys::ApplyResult;
pub use implementations::merge_keys::Dismiss;
pub use implementations::merge_keys::JumpToSource;
pub use implementations::merge_keys::NextConflict;
pub use implementations::merge_keys::PreviousConflict;
pub use implementations::merge_keys::ResolveSimpleConflicts;
pub use implementations::merge_keys::init;
pub use structs::merge_view::MergeView;

use enums::state::State;
use implementations::flash::FLASH_HOLD;
use implementations::flash_wakeup::wake_after_hold;
use implementations::merge_colors::{glide_color, pane_color};
use structs::flash::Flash;
use structs::panes::Panes;

pub use crate::api::MergeViewEvent;
