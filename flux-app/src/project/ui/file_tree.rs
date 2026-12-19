//! Project file tree: a panel to the left of the text (⌘1 shows/hides it, ⇧⌘E focuses it).
//!
//! State lives in `flux_fs::tree::FileTree`: which directories have been read and which are
//! expanded. Directories are read only in the background (`flux_fs::list_dir`): the root when the
//! panel is created, the others when they are expanded or when the tree navigates to the active
//! tab's file ([`FileTreePanel::reveal`]). The response to a stale read request (the directory was
//! requested again in the meantime) is discarded by request number. Changes on disk are reported by
//! `flux_fs::Watcher`: events are coalesced, and only the directories that have been read and are
//! affected by them are re-read.
//!
//! Operations — create, rename, move (⌘X ⌘V, drag and drop), copy, delete to the Trash — also run
//! in the background; the affected directories are re-read right after them, without waiting for
//! events. Workspace updates the open documents in response to [`FileTreeEvent`] events.
//!
//! The system clipboard and Finder or Explorer: ⌘C and ⌘X also put the item there as a file, so
//! Finder and Explorer paste it; ⌘V pastes the files they copied or cut, and files dragged from
//! them drop into the folder under the pointer ([`paste_source`]).
//!
//! Motion (`crate::base::motion`): a directory the user opens turns its chevron, crossfades its icon and
//! unfolds its rows, one closed turns it back; whenever the rows change under the eye (a directory
//! opened or closed, files that came, went or were renamed on disk) the rows that stay glide to
//! their new places, the new ones unfold as the rows below make way, the ones gone fade as the rows
//! below close over them ([`Reflow`]); a row that has just arrived (a new file, a renamed, moved or
//! copied one) glows for a moment; names fade to a new Git color; the drop highlight crossfades
//! from one directory to the next. The rows are recycled, so all of it is kept here, by path and
//! time, not by the rows. A reveal and Collapse All simply happen.

/// The enums, one per file.
mod enums {
    pub(super) mod edit_target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod clipboard;
    pub(super) mod dragged_entry;
    pub(super) mod edit;
    pub(super) mod file_tree_panel;
    pub(super) mod glow;
    pub(super) mod gone;
    pub(super) mod menu;
    pub(super) mod reflow;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod dragged_entry;
    pub(super) mod file_names;
    pub(super) mod file_transfer;
    pub(super) mod file_tree_panel;
    pub(super) mod key_bindings;
    mod reflow;
    pub(super) mod row_changes;
    pub(super) mod row_layout;
}

pub(crate) use crate::project::api::FileTreeEvent;
use enums::edit_target::EditTarget;
use implementations::file_names::{check_name, display_name, relative_path, stem_range};
use implementations::file_transfer::{
    can_drop_into, children_rows, drop_band, drop_dir, files_drag_exit, files_drop_dir,
    paste_source,
};
use implementations::file_tree_panel::TEXT_SIZE;
pub(crate) use implementations::key_bindings::ToggleFocus;
pub(crate) use implementations::key_bindings::ToggleOpen;
pub(crate) use implementations::key_bindings::init;
use implementations::key_bindings::{
    Cancel, CancelEdit, Collapse, CollapseAll, ConfirmEdit, Copy, Cut, Duplicate, Expand,
    OpenKeepFocus, Paste, Rename, RevealInFinder, SelectFirst, SelectLast, SelectNext,
    SelectNextPage, SelectPrevious, SelectPreviousPage, ShowContextMenu,
};
use implementations::key_bindings::{
    CopyPath, CopyRelativePath, MoveToTrash, NewFile, NewFolder, Open,
};
use implementations::row_changes::{reflow, renamed_on_disk, renamed_to};
use implementations::row_layout::{
    MUTED_ICON_ALPHA, NAME_GAP, ROW_GROUP, ROW_HEIGHT, ROW_INSET, ROW_PADDING, drop_overlay,
    folder_icon_turning, name_offset, reflow_style, row_body, row_shell,
};
use structs::clipboard::Clipboard;
pub(crate) use structs::dragged_entry::DraggedEntry;
use structs::edit::Edit;
pub(crate) use structs::file_tree_panel::FileTreePanel;
use structs::glow::Glow;
use structs::gone::Gone;
use structs::menu::Menu;
use structs::reflow::Reflow;
