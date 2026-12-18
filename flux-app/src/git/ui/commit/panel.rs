//! The commit window: the left island in place of the project tree (⌘0, ⌘K), as the Commit tool
//! window of JetBrains IDEs.
//!
//! - The changed files of every repository: "Changes" and "Unversioned Files" (with several
//!   repositories — under a node per repository with its branch), grouped by directory (or flat,
//!   with the directory dimmed after the name). Checkboxes decide what the commit takes: a file
//!   wholly, partly (only some of its changes — set in the diff viewer), or not at all; a group or a
//!   directory checks everything inside. What is checked lives in `GitStore`, so the diff viewer and
//!   this window agree.
//! - The keyboard: ↑↓, ←→ (collapse, expand), Space (checkbox), ↵ / ⌘D / double click (diff), F4 /
//!   ⌘↓ (open the file), ⌥⌘Z (rollback), ⇥ (to the message), Esc (back to the editor); the context
//!   menu (right button, ⇧F10).
//! - The message (the code font, history of recent messages), Amend (the last commit's message comes
//!   into an empty field), "Commit" (⌘↵) and "Commit and Push…" (⌥⇧⌘K: the push dialog after).
//!
//! - Two tabs, as in JetBrains IDEs: "Commit" and "Stash" (the stashes — [`crate::git::stash_panel`]);
//!   each has its toolbar under the tabs.
//! - "Merge Conflicts" first in a repository with conflicted files: no checkboxes (they can't be
//!   committed until resolved), "Resolve" opens the Conflicts dialog, ↵ the merge tool; a banner
//!   says what operation is in progress (merging, rebasing 2/5…) with Continue / Skip / Abort.
//! - "Claude · <session>" changelists (part 9.2, as the changelists of JetBrains IDEs): the files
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
//! Motion (`crate::base::motion`): a node the user opens turns its chevron and unfolds its rows; rows
//! that arrive with a new status (a file entering a changelist, a new file) unfold one after
//! another, and the empty state fades in. The rows are recycled, so their arrivals are kept here, by
//! key and time. The tab's underline glides to the tab chosen and its content fades in; the
//! selection's color fades when the list gains or loses focus (a selection moved with the keyboard
//! is there at once); a message put into the field (Claude's, Amend's, the history's) fades in.

/// The enums, one per file.
mod enums {
    pub(super) mod banner_action;
    pub(super) mod commit_tab;
    pub(super) mod group_kind;
    pub(super) mod row_key;
    pub(super) mod row_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod claude_file;
    pub(super) mod claude_groups;
    pub(super) mod claude_list;
    pub(super) mod claude_target;
    pub(super) mod commit_panel;
    pub(super) mod dir_tree;
    pub(super) mod included;
    pub(super) mod menu;
    pub(super) mod message_file;
    pub(super) mod repo_label;
    pub(super) mod row;
    pub(super) mod tab_places;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod change_rows;
    pub(super) mod claude_groups;
    pub(super) mod commit_keys;
    pub(super) mod commit_panel;
    pub(super) mod committing;
    pub(super) mod dir_tree;
    pub(super) mod group_kind;
    pub(super) mod merge_commits;
    pub(super) mod message_generation;
    pub(super) mod message_history;
    pub(super) mod panel_elements;
    pub(super) mod rollback;
    pub(super) mod row;
    pub(super) mod tab_places;
}

pub(crate) use enums::banner_action::BannerAction;
pub use enums::commit_tab::CommitTab;
pub(crate) use enums::group_kind::GroupKind;
pub(crate) use enums::row_key::RowKey;
pub(crate) use enums::row_kind::RowKind;
pub(crate) use implementations::change_rows::aggregate;
pub(crate) use implementations::change_rows::build_rows;
pub(crate) use implementations::change_rows::partial_content;
pub(crate) use implementations::change_rows::row_id;
pub(crate) use implementations::change_rows::selection;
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
pub(crate) use implementations::merge_commits::banner_text;
pub(crate) use implementations::merge_commits::merge_commit_problem;
pub(crate) use implementations::message_generation::clean_message;
pub(crate) use implementations::message_generation::message_prompt;
pub(crate) use implementations::message_generation::unified_diff;
pub(crate) use implementations::rollback::confirm_rollback;
pub(crate) use implementations::rollback::restore_originals;
pub(crate) use structs::claude_file::ClaudeFile;
pub(crate) use structs::claude_groups::ClaudeGroups;
pub(crate) use structs::claude_list::ClaudeList;
pub use structs::commit_panel::CommitPanel;
pub(crate) use structs::message_file::MessageFile;
pub(crate) use structs::repo_label::RepoLabel;
pub(crate) use structs::row::Row;

use implementations::change_rows::{checkable, file_row, places, rows_under, split_relative};
use implementations::commit_panel::{CHEVRON_WIDTH, LISTED_FILES};
use implementations::committing::run_commit;
use implementations::merge_commits::open_conflict;
use implementations::message_generation::file_name;
use implementations::message_history::history_label;
use implementations::panel_elements::{chevron, link, tab_underline};
use implementations::rollback::follow_rollback;
use structs::claude_target::ClaudeTarget;
use structs::dir_tree::DirTree;
use structs::included::Included;
use structs::menu::Menu;
use structs::tab_places::TabPlaces;

pub(crate) use crate::git::api::CommitPanelEvent;
