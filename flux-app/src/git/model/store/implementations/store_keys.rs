//! The keys of git and the window-level actions the workspace handles.

use gpui::{App, Context, Div, InteractiveElement, KeyBinding, NoAction, actions};

use crate::git::actions::{OpenCompareDiff, ShowGitOutput};
use crate::i18n::tr;
use crate::workspace::Workspace;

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
    crate::base::keymap::bind_keys(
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

/// Window-level git actions: handled by the workspace (they open its windows).
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, _: &Commit, window, cx| this.show_commit_window(true, window, cx)),
    )
    .on_action(
        cx.listener(|this, _: &ToggleCommitWindow, window, cx| {
            this.toggle_commit_window(window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, _: &Push, window, cx| crate::git::push_dialog::open(this, window, cx)),
    )
    .on_action(cx.listener(|this, _: &VcsOperations, window, cx| {
        crate::git::vcs_menu::open(this, window, cx)
    }))
    .on_action(cx.listener(|this, _: &ShowDiff, window, cx| {
        if let Some(path) = this.active_path(cx) {
            this.open_diff(path, window, cx)
        }
    }))
    .on_action(
        cx.listener(|this, _: &Refresh, _, cx| this.git().update(cx, |git, cx| git.refresh(cx))),
    )
    .on_action(cx.listener(|_, action: &ShowGitOutput, window, cx| {
        // The answer doesn't matter: the dialog only shows git's output.
        drop(
            crate::base::dialog::Dialog::info(action.title.clone())
                .details(action.output.clone())
                .primary(tr("OK"))
                .show(window, cx),
        );
    }))
    .on_action(cx.listener(|this, action: &OpenCompareDiff, window, cx| {
        this.open_compare(
            action.path.clone(),
            action.repo,
            action.left.clone(),
            action.right.clone(),
            window,
            cx,
        )
    }))
}
