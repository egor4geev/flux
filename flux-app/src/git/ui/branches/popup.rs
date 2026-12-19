//! The branches popup (⇧⌘B, a click on the branch chip in the title bar, "Branches…" in ⌃V), as
//! the Git Branches popup of JetBrains IDEs: a search field over a tree of the actions (Update
//! Project, Commit, Push, New Branch, Checkout Tag or Revision), the recent, local and remote
//! branches (by prefix: `feature/…` is a folder; remote branches under their remote) and tags;
//! favorites starred and on top of their section; a branch's actions in a submenu to the right
//! (→ or ↵ opens it, ← closes it; over the popup's right part when the window has no room there).
//! With several repositories — a node per repository.
//!
//! The popup only shows and dispatches: a submenu item or an action row closes the popup, gives
//! focus back to where it was and dispatches its action there; the flows (`branch_dialogs`,
//! `git::sync`, `compare_dialog`) do the work. Typing filters everything (fuzzy, as the palette);
//! Space stars the selected branch (branch names have no spaces); a double click checks it out.

/// The structs, one per file.
mod structs {
    pub(super) mod branches_popup;
    pub(super) mod submenu;
    pub(super) mod submenu_placement;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branches_popup;
    pub(super) mod popup_keys;
    pub(super) mod popup_opening;
    pub(super) mod submenu;
}

pub use implementations::popup_keys::Collapse;
pub use implementations::popup_keys::Confirm;
pub use implementations::popup_keys::Dismiss;
pub use implementations::popup_keys::Expand;
pub use implementations::popup_keys::SelectNext;
pub use implementations::popup_keys::SelectNextPage;
pub use implementations::popup_keys::SelectPrevious;
pub use implementations::popup_keys::SelectPreviousPage;
pub use implementations::popup_keys::ToggleFavorite;
pub use implementations::popup_keys::init;
pub use implementations::popup_keys::workspace_actions;
pub use implementations::popup_opening::branch_chip;
pub use implementations::popup_opening::open;
pub use structs::branches_popup::BranchesPopup;

use implementations::popup_opening::WIDTH;
use structs::submenu::Submenu;
use structs::submenu_placement::SubmenuPlacement;
