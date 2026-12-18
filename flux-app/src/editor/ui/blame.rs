//! Annotations (part E of stage 6.3), as JetBrains' "Annotate with Git Blame": a column left of the
//! line numbers with the date and the author of the last change of every line, its background
//! brighter for newer commits. A run of lines from one commit is labelled once. Hovering shows the
//! commit (hash, author, date, the whole message), a click shows it in the Git window's log, the
//! right button opens the gutter's menu (Copy Revision Number, Show Diff, Show in Git Log, Close
//! Annotations; on a gutter without annotations — Annotate with Git Blame).
//!
//! ⌥⌘A (`git::Annotate`) turns them on and off for the active file. git annotates the editor's text
//! (`--contents`): unsaved lines are "not committed yet" and have no label. While the user types,
//! the labels follow their lines through the edit and are read again a moment after the last
//! keystroke; after a commit or a checkout (HEAD moved) — right away.
//!
//! Also here: Show History (the active file) and Show History for Selection (its selected lines) —
//! tabs of the Git window, which `git::ShowHistory` opens.

/// The structs, one per file.
mod structs {
    pub(super) mod annotations;
    pub(super) mod blame_paint;
    pub(super) mod blame_state;
    pub(super) mod commit_popup;
    pub(super) mod gutter_menu;
    pub(super) mod width_glide;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod annotations;
    pub(super) mod blame_column;
    pub(super) mod blame_labels;
    pub(super) mod blame_mouse;
    pub(super) mod blame_paint;
    pub(super) mod blame_popups;
    pub(super) mod blame_state;
    pub(super) mod blame_toggle;
    pub(super) mod blame_workspace;
    pub(super) mod commit_commands;
    pub(super) mod width_glide;
}

pub use implementations::blame_column::column_width;
pub use implementations::blame_column::prepaint;
pub(crate) use implementations::blame_labels::date;
pub use implementations::blame_mouse::mouse_down;
pub use implementations::blame_mouse::mouse_moved;
pub use implementations::blame_mouse::secondary_click;
pub use implementations::blame_popups::render;
pub use implementations::blame_toggle::head_moved;
pub use implementations::blame_toggle::path_changed;
pub use implementations::blame_toggle::text_changed;
pub use implementations::blame_toggle::toggle;
pub use implementations::blame_workspace::workspace_actions;
pub use implementations::commit_commands::CloseAnnotations;
pub use implementations::commit_commands::CopyAnnotationRevision;
pub use implementations::commit_commands::ShowAnnotationDiff;
pub use implementations::commit_commands::ShowAnnotationInLog;
pub use implementations::commit_commands::actions;
pub use structs::blame_paint::BlamePaint;
pub use structs::blame_state::BlameState;

use implementations::blame_column::hit;
use implementations::blame_labels::{OLDEST_SHADE, date_time, shades, short_author};
use implementations::commit_commands::{copy_revision, show_diff, show_in_log};
use structs::annotations::Annotations;
use structs::commit_popup::CommitPopup;
use structs::gutter_menu::GutterMenu;
use structs::width_glide::WidthGlide;
