//! The commit panel: the left island in place of the project tree (⌘0, ⌘K), or the left half of the "Changes" window
//! ([`crate::commit_window`]).
//!
//! - The changed files of every repository: "Changes" and "Unversioned Files" (with several
//!   repositories — under a node per repository with its branch), flat, with the directory dimmed
//!   after the name (or grouped by directory). Checkboxes decide what the commit takes: a file
//!   wholly, partly (only some of its changes — set in the diff viewer), or not at all; a group or a
//!   directory checks everything inside. What is checked lives in `GitStore`, so the diff viewer and
//!   this window agree.
//! - The keyboard: ↑↓, ←→ (collapse, expand), Space (checkbox), ↵ / ⌘D / double click (diff), F4 /
//!   ⌘↓ (open the file), ⌥⌘Z (rollback), ⇥ (to the message), Esc (back to the editor); the context
//!   menu (right button, ⇧F10).
//! - The message (the code font, history of recent messages), Amend (the last commit's message comes
//!   into an empty field), "Commit 3" (⌘↵) and "Commit and Push…" (⌥⇧⌘K: the push dialog after). What stops a commit is
//!   said under the field.
//!
//! - Two tabs: "Commit" and "Stash" with their number (the stashes — [`crate::stash_panel`]); each has its toolbar under
//!   the tabs; beside them, the "Changes" window and hiding.
//! - "Merge Conflicts" first in a repository with conflicted files: no checkboxes (they can't be
//!   committed until resolved), "Resolve" opens the Conflicts dialog, ↵ the merge tool; a banner
//!   says what operation is in progress (merging, rebasing 2/5…) with Continue / Skip / Abort.
//! - "Claude · `<session>`" changelists (part 9.2, as the changelists of JetBrains IDEs): the files
//!   a Claude session changed leave "Changes" for its group while they have uncommitted changes (a
//!   file two sessions changed belongs to the later one). Their checkboxes commit Claude's work as
//!   any others; ↵ shows the file against its text before Claude, ⌥⌘Z rolls it back to that text;
//!   a commit, a rollback or "Move to Changes" takes the file out of the session's list.
//! - "Generate Commit Message with Claude" (as JetBrains AI Assistant's): the checked changes and
//!   the recent commit subjects go to `claude -p` (Haiku), the answer into the field.
//!
//! A commit first saves the open documents it takes, then commits each repository: a file checked
//! partly goes in as its HEAD version with only the checked changes applied (`flux_git::apply_hunks`).
//! A merge in progress is committed as a whole (every change of its repository, nothing partly,
//! no conflicts left; the message comes from git's MERGE_MSG) — the commit concludes the merge.
//! A rollback asks first, then git puts the files back and the open documents follow (one undoable
//! edit each, saved).
//!
//! Motion (`flux_base::motion`): a node the user opens turns its chevron and unfolds its rows; rows
//! that arrive with a new status (a file entering a changelist, a new file) unfold one after
//! another, and the empty state fades in. The rows are recycled, so their arrivals are kept here, by
//! key and time. The content of the tab chosen fades in; the
//! selection's color fades when the list gains or loses focus (a selection moved with the keyboard
//! is there at once); a message put into the field (Claude's, Amend's, the history's) fades in.

/// The enums, one per file.
mod enums {
    pub(super) mod commit_tab;
}
/// The structs, one per file.
mod structs {
    pub(super) mod commit_panel;
    pub(super) mod menu;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod agent_lists;
    pub(super) mod agent_rollback;
    pub(super) mod commit_keys;
    pub(super) mod commit_panel;
    pub(super) mod commit_run;
    pub(super) mod committing;
    pub(super) mod compose;
    pub(super) mod conflict_actions;
    pub(super) mod file_actions;
    pub(super) mod generating;
    pub(super) mod header;
    pub(super) mod menus;
    pub(super) mod merge_commits;
    pub(super) mod message;
    pub(super) mod panel_elements;
    pub(super) mod rollback;
    pub(super) mod rows_view;
    pub(super) mod tree;
    pub(super) mod view;
}

pub use enums::commit_tab::CommitTab;
pub use implementations::commit_keys::AcceptTheirs;
pub use implementations::commit_keys::AcceptYours;
pub use implementations::commit_keys::AddToGitignore;
pub use implementations::commit_keys::Cancel;
pub use implementations::commit_keys::Collapse;
pub use implementations::commit_keys::CollapseAll;
pub use implementations::commit_keys::CommitAndPush;
pub use implementations::commit_keys::CommitChanges;
pub use implementations::commit_keys::CopyPath;
pub use implementations::commit_keys::Delete;
pub use implementations::commit_keys::Expand;
pub use implementations::commit_keys::ExpandAll;
pub use implementations::commit_keys::FocusMessage;
pub use implementations::commit_keys::GenerateCommitMessage;
pub use implementations::commit_keys::JumpToSource;
pub use implementations::commit_keys::MergeFile;
pub use implementations::commit_keys::MoveToChanges;
pub use implementations::commit_keys::OpenChangesWindow;
pub use implementations::commit_keys::Refresh;
pub use implementations::commit_keys::Rollback;
pub use implementations::commit_keys::SelectFirst;
pub use implementations::commit_keys::SelectLast;
pub use implementations::commit_keys::SelectNext;
pub use implementations::commit_keys::SelectPrevious;
pub use implementations::commit_keys::ShowCommitTab;
pub use implementations::commit_keys::ShowContextMenu;
pub use implementations::commit_keys::ShowDiff;
pub use implementations::commit_keys::ShowDiffWithHead;
pub use implementations::commit_keys::ShowStashTab;
pub use implementations::commit_keys::StashSelectedFiles;
pub use implementations::commit_keys::ToggleAmend;
pub use implementations::commit_keys::ToggleChecked;
pub use implementations::commit_keys::ToggleGroupByDirectory;
pub use implementations::commit_keys::init;
pub(crate) use implementations::panel_elements::selection;
pub(crate) use implementations::rollback::confirm_rollback;
pub use structs::commit_panel::CommitPanel;

use implementations::committing::run_commit;
use implementations::merge_commits::open_conflict;
use implementations::panel_elements::ROW_INSET;
use implementations::rollback::{LISTED_FILES, follow_rollback};
use structs::menu::Menu;

pub use crate::api::CommitPanelEvent;
