//! The merge tool's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    merge_tool,
    [
        /// F7: the next block that waits for a decision.
        NextConflict,
        /// ⇧F7: the previous one.
        PreviousConflict,
        /// ⌃⌘→: the left side of the current block goes into the result.
        AcceptLeftChange,
        /// ⌃⌘←: the right side of the current block goes into the result.
        AcceptRightChange,
        /// ⌘↵: write the result and mark the file resolved.
        ApplyResult,
        /// F4: the file in its own tab.
        JumpToSource,
        /// What needs no thought: changes of one side, conflicts of different words.
        ResolveSimpleConflicts,
        /// ⎋: closes the window.
        Dismiss,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("MergeView");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("f7", NextConflict, context),
            KeyBinding::new("shift-f7", PreviousConflict, context),
            // The same keys as "Accept Left Side" in the diff: the arrow points where the text goes.
            KeyBinding::new("cmd-ctrl-right", AcceptLeftChange, context),
            KeyBinding::new("cmd-ctrl-left", AcceptRightChange, context),
            KeyBinding::new("cmd-enter", ApplyResult, context),
            KeyBinding::new("f4", JumpToSource, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
