//! The diff viewer's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    diff,
    [
        /// F7: the next changed block.
        NextDifference,
        /// ⇧F7: the previous changed block.
        PreviousDifference,
        /// F4, ⌘↓: the file at the cursor, in its own tab.
        JumpToSource,
        /// ⌃⌘→: the HEAD lines of the block at the cursor go back into the working copy.
        RevertChange,
        /// ⌥⌘Z: the whole file goes back to HEAD, after a question.
        RollbackFile,
        /// Side by side ↔ unified.
        ToggleUnified,
        /// ⌘↵ on a proposal (Claude's, a plugin's): the right side is the answer.
        AcceptProposal,
        /// A proposal is refused.
        RejectProposal,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("DiffView");
    // Over what the keys do in an editor of its own: the end of the text, the lines at the caret.
    let text = Some("DiffView > Editor");
    flux_base::keymap::bind_keys(
        cx,
        [
            // As in the diff of JetBrains IDEs.
            KeyBinding::new("f7", NextDifference, context),
            KeyBinding::new("shift-f7", PreviousDifference, context),
            KeyBinding::new("f4", JumpToSource, context),
            KeyBinding::new("cmd-down", JumpToSource, context),
            KeyBinding::new("cmd-down", JumpToSource, text),
            KeyBinding::new("alt-cmd-z", RollbackFile, context),
            KeyBinding::new("alt-cmd-z", RollbackFile, text),
            // "Accept Left Side": the HEAD block replaces the working copy's.
            KeyBinding::new("cmd-ctrl-right", RevertChange, context),
            KeyBinding::new("cmd-enter", AcceptProposal, context),
        ],
    );
}
