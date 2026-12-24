//! Git in the editor: the HEAD version of the document (from `GitStore`) and the changed blocks of
//! the unsaved text against it, as markers at the left edge of the gutter — added green, modified accent, deleted
//! a red wedge between lines. A click on a marker shows the change: what it
//! replaced, with Previous / Next (F7 around them), Rollback, Show Diff and Copy. ⌥⌘Z rolls back the changes under the
//! cursors, ⌃⌥⇧↓ / ⌃⌥⇧↑ go to the next / previous change.
//!
//! The blocks are computed in the background, a moment after the last keystroke; meanwhile the old
//! ones follow the edits (their lines are mapped through the change), so the markers don't jump.
//! Line endings: the HEAD version and the text are compared without `\r` before `\n`, so a file
//! checked out with CRLF (`core.autocrlf`) isn't all changed.

/// The structs, one per file.
mod structs {
    pub(super) mod change_popup;
    pub(super) mod git_state;
    pub(super) mod gutter_paint;
    pub(super) mod place;
    pub(super) mod popup_motion;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod change_actions;
    pub(super) mod change_tracking;
    pub(super) mod git_state;
    pub(super) mod gutter_keys;
    pub(super) mod gutter_paint;
    pub(super) mod markers;
    pub(super) mod popup_display;
    pub(super) mod popup_motion;
}

pub use implementations::change_tracking::path_changed;
pub use implementations::change_tracking::set_base;
pub use implementations::change_tracking::text_changed;
pub use implementations::gutter_keys::NextChange;
pub use implementations::gutter_keys::PreviousChange;
pub use implementations::gutter_keys::RollbackLines;
pub use implementations::gutter_keys::actions;
pub use implementations::gutter_keys::init;
pub use implementations::markers::mouse_down;
pub use implementations::markers::prepaint;
pub use implementations::popup_display::extend_key_context;
pub use implementations::popup_display::render;
pub use structs::git_state::GitState;
pub use structs::gutter_paint::GutterPaint;
pub use structs::popup_motion::PopupMotion;

use implementations::change_actions::{
    cursor_lines, display_lines, go_to_change, line_char, line_span, rollback, rollback_at_cursors,
    touches,
};
use implementations::change_tracking::compute;
#[cfg(test)]
use implementations::change_tracking::shift_hunks;
use implementations::popup_display::{hide_popup, open_popup, show_at_cursor, step_popup};
use structs::change_popup::ChangePopup;
use structs::place::Place;
