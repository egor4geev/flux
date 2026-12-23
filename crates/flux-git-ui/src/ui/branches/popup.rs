//! The branches popup (⇧⌘B, a click on the branch in the title bar, "Branches…" in ⌃V), as
//! the Git Branches popup of JetBrains IDEs: a search field over a tree of the actions (Update
//! Project, Commit, Push, New Branch, Checkout Tag or Revision), the recent, local and remote
//! branches (by prefix: `feature/…` is a folder; remote branches under their remote) and tags;
//! favorites starred and on top of their section; a branch's actions in a submenu to the right
//! (→ or ↵ opens it, ← closes it; in the popup's place when the window has no room beside it).
//! With several repositories — a node per repository. A line under the search field tells what git
//! is doing, what failed, and what a repository is left in (a merge, a rebase, a detached HEAD).
//!
//! The popup only shows and dispatches: a submenu item or an action row closes the popup, gives
//! focus back to where it was and dispatches its action there; the flows (`branch_dialogs`,
//! `git::sync`, `compare_dialog`) do the work. Typing filters everything (fuzzy, as the palette);
//! Space stars the selected branch (branch names have no spaces); a double click checks it out.

/// The enums, one per file.
mod enums {
    pub(super) mod side;
}
/// The structs, one per file.
mod structs {
    pub(super) mod branches_popup;
    pub(super) mod state_line;
    pub(super) mod submenu;
    pub(super) mod submenu_placement;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branches_popup;
    pub(super) mod measures;
    pub(super) mod navigation;
    pub(super) mod popup_keys;
    pub(super) mod popup_view;
    pub(super) mod rows_view;
    pub(super) mod running;
    pub(super) mod state_line;
    pub(super) mod submenu;
    pub(super) mod submenu_opening;
    pub(super) mod submenu_view;
}

pub use implementations::measures::{WIDTH, place};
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
pub use structs::branches_popup::BranchesPopup;

use enums::side::Side;
use structs::state_line::StateLine;
use structs::submenu::Submenu;
use structs::submenu_placement::SubmenuPlacement;
