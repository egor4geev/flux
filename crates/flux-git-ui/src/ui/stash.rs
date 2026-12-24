//! Stashes: the commit window's second tab lists the stashes of every repository (the message over
//! the place, the branch and the age) and, under them, the files of the selected one with their
//! lines; Apply, Pop, Unstash as Branch…, Drop, Clear; and the Stash Changes… dialog (a message,
//! untracked files, keep index — or only the files selected in the commit window). An unstash that
//! conflicts leaves the stash and opens the Conflicts dialog. In the big window the diff of the
//! chosen file is beside the panel ([`StashPanel::target`]).
//!
//! - The keyboard: ↑↓, → or ↵ (to the files), ← (back), ↵ on a file (its diff), ⌘⌫ (Drop, after a
//!   question), ⇧F10 (the context menu), Esc (back to the editor).
//! - Stashes are read only while the tab is shown (`GitStore::stashes`), then they follow the refs.
//! - The flows that need the window (the dialogs) go through actions the workspace handles;
//!   questions and git operations run right here.
//!
//! Motion (`flux_base::motion`), as in the Commit tab: a repository the user opens turns its
//! chevron and unfolds its stashes; a stash that arrives (a new one) unfolds, the empty state fades
//! in. The rows are recycled, so the arrivals are kept here, by key and time.

/// The enums, one per file.
mod enums {
    pub(super) mod stash_panel_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod menu;
    pub(super) mod stash_dialog;
    pub(super) mod stash_panel;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod menus;
    mod operations;
    mod reading;
    mod rows_view;
    mod selection;
    pub(super) mod stash_dialog;
    pub(super) mod stash_keys;
    pub(super) mod stash_panel;
    pub(super) mod unstashing;
}

pub use enums::stash_panel_event::StashPanelEvent;
pub use implementations::stash_keys::Apply;
pub use implementations::stash_keys::Cancel;
pub use implementations::stash_keys::Clear;
pub use implementations::stash_keys::Collapse;
pub use implementations::stash_keys::Confirm;
pub use implementations::stash_keys::Dismiss;
pub use implementations::stash_keys::Drop;
pub use implementations::stash_keys::Expand;
pub use implementations::stash_keys::NextRepo;
pub use implementations::stash_keys::Open;
pub use implementations::stash_keys::Pop;
pub use implementations::stash_keys::PreviousRepo;
pub use implementations::stash_keys::Refresh;
pub use implementations::stash_keys::SelectFirst;
pub use implementations::stash_keys::SelectLast;
pub use implementations::stash_keys::SelectNext;
pub use implementations::stash_keys::SelectPrevious;
pub use implementations::stash_keys::ShowContextMenu;
pub use implementations::stash_keys::ShowFileDiff;
pub use implementations::stash_keys::UnstashAsBranch;
pub use implementations::stash_keys::init;
pub(crate) use implementations::unstashing::confirm_drop;
pub use implementations::unstashing::drop_by_oid;
pub use implementations::unstashing::stash_by_oid;
pub(crate) use implementations::unstashing::unstash;
pub use implementations::unstashing::unstash_to_branch_dialog;
pub use structs::stash_dialog::StashDialog;
pub use structs::stash_panel::StashPanel;

use structs::menu::Menu;

pub(crate) use crate::actions::StashSelected;
