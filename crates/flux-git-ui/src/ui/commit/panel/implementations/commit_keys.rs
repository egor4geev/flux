//! The keys of the commit window: the list, the message field, the tabs, the whole window.

use gpui::{App, KeyBinding, actions};

// The list of changes (context "CommitChanges"): the message field is outside it, so Space and the
// arrows keep typing there.
actions!(
    commit_panel,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        Expand,
        Collapse,
        ToggleChecked,
        ShowDiff,
        JumpToSource,
        Rollback,
        Delete,
        CopyPath,
        AddToGitignore,
        ExpandAll,
        CollapseAll,
        ToggleGroupByDirectory,
        ShowContextMenu,
        FocusMessage,
        Cancel,
        Refresh,
        /// A conflicted file: the merge tool.
        MergeFile,
        /// A conflicted file: our side whole.
        AcceptYours,
        /// A conflicted file: their side whole.
        AcceptTheirs,
        /// The selected files into a stash (the Stash Changes dialog for them).
        StashSelectedFiles,
        /// A file of a Claude changelist: its diff against HEAD (↵ shows it against its text
        /// before Claude).
        ShowDiffWithHead,
        /// The selected files of a Claude changelist go back to "Changes" (the session forgets
        /// them).
        MoveToChanges,
    ]
);

// The message field's tools (context "CommitPanel").
actions!(
    commit_panel,
    [
        /// Claude writes the commit message for the checked changes (a second time: stops it).
        GenerateCommitMessage,
    ]
);

// The tabs of the window.
actions!(commit_panel, [ShowCommitTab, ShowStashTab]);

// The whole window (context "CommitPanel"): also from the message field.
actions!(
    commit_panel,
    [
        CommitChanges,
        CommitAndPush,
        ToggleAmend,
        /// The panel in a big window, with the diff of the chosen file beside it.
        OpenChangesWindow
    ]
);

pub fn init(cx: &mut App) {
    let list = Some("CommitChanges");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, list),
            KeyBinding::new("up", SelectPrevious, list),
            KeyBinding::new("home", SelectFirst, list),
            KeyBinding::new("end", SelectLast, list),
            KeyBinding::new("right", Expand, list),
            KeyBinding::new("left", Collapse, list),
            KeyBinding::new("space", ToggleChecked, list),
            // As in the Commit tool window of JetBrains IDEs.
            KeyBinding::new("enter", ShowDiff, list),
            KeyBinding::new("cmd-d", ShowDiff, list),
            KeyBinding::new("f4", JumpToSource, list),
            KeyBinding::new("cmd-down", JumpToSource, list),
            KeyBinding::new("alt-cmd-z", Rollback, list),
            KeyBinding::new("cmd-backspace", Delete, list),
            KeyBinding::new("alt-cmd-c", CopyPath, list),
            KeyBinding::new("shift-f10", ShowContextMenu, list),
            KeyBinding::new("tab", FocusMessage, list),
            KeyBinding::new("escape", Cancel, list),
        ],
    );
    let panel = Some("CommitPanel");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-enter", CommitChanges, panel),
            KeyBinding::new("alt-shift-cmd-k", CommitAndPush, panel),
        ],
    );
    // The same panel in its big window.
    crate::ui::commit::window::init(cx);
}
