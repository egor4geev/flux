//! Stashes, as the Stash tab of the Commit tool window in JetBrains IDEs: the commit window's
//! second tab lists the stashes of every repository (message, branch, age), a stash opens to its
//! files, a double click on a file shows its diff (the stash against the commit it was made on);
//! Apply, Pop, Unstash as Branch…, Drop, Clear; and the Stash Changes… dialog (a message, untracked
//! files, keep index — or only the files selected in the commit window). An unstash that conflicts
//! leaves the stash and opens the Conflicts dialog.
//!
//! - The keyboard: ↑↓, ←→ (a stash's files), ↵ (the diff of a file; on a stash, its files), ⌫
//!   (Drop, after a question), ⇧F10 (the context menu), Esc (back to the editor).
//! - Stashes are read only while the tab is shown (`GitStore::stashes`), then they follow the refs.
//!   A stash's files are read when it is opened and kept by its commit (a stash never changes).
//! - The flows that need the window (the dialogs) go through actions the workspace handles
//!   ([`workspace_actions`]); questions and git operations run right here.
//!
//! Motion (`crate::base::motion`), as in the Commit tab: a node the user opens turns its chevron and
//! unfolds its rows; a stash that arrives (a new one) unfolds, the empty state fades in, the
//! selection's color fades when the list gains or loses focus. The rows are recycled, so the
//! arrivals are kept here, by key and time.

/// The enums, one per file.
mod enums {
    pub(super) mod stash_files;
    pub(super) mod stash_key;
    pub(super) mod stash_panel_event;
    pub(super) mod stash_row_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod dialog_repo;
    pub(super) mod menu;
    pub(super) mod repo_stashes;
    pub(super) mod stash_dialog;
    pub(super) mod stash_panel;
    pub(super) mod stash_row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod panel_elements;
    pub(super) mod stash_dialog;
    pub(super) mod stash_keys;
    pub(super) mod stash_names;
    pub(super) mod stash_panel;
    pub(super) mod stash_row;
    pub(super) mod stash_rows;
    pub(super) mod unstashing;
}

pub(crate) use enums::stash_files::StashFiles;
pub(crate) use enums::stash_key::StashKey;
pub use enums::stash_panel_event::StashPanelEvent;
pub(crate) use enums::stash_row_kind::StashRowKind;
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
pub use implementations::stash_keys::UnstashAsBranch;
pub use implementations::stash_keys::init;
pub use implementations::stash_keys::workspace_actions;
pub(crate) use implementations::stash_names::diff_sides;
pub(crate) use implementations::stash_names::stash_label;
pub(crate) use implementations::stash_names::stash_name;
pub(crate) use implementations::stash_names::stash_title;
pub(crate) use implementations::stash_rows::build_rows;
pub(crate) use implementations::unstashing::confirm_drop;
pub(crate) use implementations::unstashing::unstash;
pub(crate) use structs::repo_stashes::RepoStashes;
pub use structs::stash_dialog::StashDialog;
pub use structs::stash_panel::StashPanel;
pub(crate) use structs::stash_row::StashRow;

use implementations::panel_elements::{age, chevron, now_seconds};
use implementations::stash_names::stash_place;
use implementations::stash_panel::CHEVRON_WIDTH;
use implementations::stash_rows::rows_under;
use implementations::unstashing::{drop_by_oid, unstash_to_branch};
use structs::dialog_repo::DialogRepo;
use structs::menu::Menu;

pub(crate) use crate::git::actions::StashSelected;
