//! Repository commands and default bindings shared by the editor and Git UI.
use gpui::{Action, App, KeyBinding, NoAction, actions};
use std::path::PathBuf;

actions!(
    git,
    [
        /// ⌘K: the commit window with focus in the message.
        Commit,
        /// ⇧⌘K: the push dialog.
        Push,
        /// ⌘0: show or hide the commit window.
        ToggleCommitWindow,
        /// ⌃V: the menu of version control operations.
        VcsOperations,
        /// The diff of the active file against HEAD.
        ShowDiff,
        /// Re-read the status of every repository.
        Refresh,
        /// ⇧⌘B: the branches popup.
        Branches,
        /// ⌘T outside a terminal: the current branches from their upstreams (merge or rebase).
        UpdateProject,
        /// The Pull dialog: a remote branch into the current one.
        Pull,
        /// Fetch every remote of every repository.
        Fetch,
        /// New Branch… from the current one.
        NewBranch,
        /// Checkout Tag or Revision…
        CheckoutRevision,
        /// The Stash Changes dialog.
        StashChanges,
        /// The Stash tab of the commit window.
        UnstashChanges,
        /// The Conflicts dialog: the conflicted files, Accept Yours / Theirs, Merge….
        ResolveConflicts,
        /// The operation in progress (a rebase, a cherry-pick…) goes on after the conflicts are
        /// resolved.
        ContinueOperation,
        /// The operation in progress is undone.
        AbortOperation,
        /// A rebase skips the commit it stopped on.
        SkipCommit,
        /// ⌘9: show or hide the Git window (the log) under the editor.
        ToggleGitWindow,
        /// ⌥⌘A: annotations (blame) of the active file in the gutter, on or off.
        Annotate,
        /// The history of the active file: a tab of the Git window.
        ShowFileHistory,
        /// The history of the selected lines of the active file.
        ShowSelectionHistory,
    ]
);

pub fn init(cx: &mut App) {
    let workspace = Some("Workspace");
    flux_base::keymap::bind_keys(
        cx,
        [
            // As in JetBrains IDEs (macOS keymap).
            KeyBinding::new("cmd-k", Commit, workspace),
            KeyBinding::new("cmd-shift-k", Push, workspace),
            KeyBinding::new("cmd-0", ToggleCommitWindow, workspace),
            KeyBinding::new("ctrl-v", VcsOperations, workspace),
            // The author's own key: JetBrains has none for the branches popup on macOS.
            KeyBinding::new("cmd-shift-b", Branches, workspace),
            // In a terminal, ⌘T is a new terminal (`terminal::actions`), as in JetBrains IDEs.
            KeyBinding::new("cmd-t", UpdateProject, workspace),
            KeyBinding::new("cmd-9", ToggleGitWindow, workspace),
            // The author's own key: JetBrains has none for Annotate on macOS.
            KeyBinding::new("alt-cmd-a", Annotate, workspace),
            // Programs in a terminal need ⌃V (vim's visual block, a literal next character).
            KeyBinding::new("ctrl-v", NoAction, Some("Terminal")),
        ],
    );
}

/// The Git window with the log, the commit selected in it (annotations, notifications).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct ShowCommitInLog {
    pub repo: usize,
    pub oid: String,
}

/// The history of a file (absolute path), or of its lines `start..=end` (1-based): a tab of the
/// Git window.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct ShowHistory {
    pub path: PathBuf,
    pub lines: Option<(u32, u32)>,
}

/// git's whole output in a dialog (an error notification's "Details").
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct ShowGitOutput {
    pub title: String,
    pub output: String,
}
