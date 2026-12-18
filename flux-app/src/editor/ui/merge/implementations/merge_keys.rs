//! The merge tool's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    merge_tool,
    [
        /// F7: the next unresolved conflict.
        NextConflict,
        /// ⇧F7: the previous unresolved conflict.
        PreviousConflict,
        /// ⌃⌘→: the conflict at the cursor is resolved with its left side.
        AcceptLeftChange,
        /// ⌃⌘←: the conflict at the cursor is resolved with its right side.
        AcceptRightChange,
        /// ⌘↵: write the result and mark the file resolved.
        ApplyResult,
        /// F4: the file in its own tab.
        JumpToSource,
        /// The magic wand: conflicts whose sides changed different words are merged.
        ResolveSimpleConflicts,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("MergeView");
    crate::base::keymap::bind_keys(
        cx,
        [
            // As in the merge window of JetBrains IDEs.
            KeyBinding::new("f7", NextConflict, context),
            KeyBinding::new("shift-f7", PreviousConflict, context),
            // The same keys as "Accept Left Side" in the diff: the arrow points where the text goes.
            KeyBinding::new("cmd-ctrl-right", AcceptLeftChange, context),
            KeyBinding::new("cmd-ctrl-left", AcceptRightChange, context),
            KeyBinding::new("cmd-enter", ApplyResult, context),
            KeyBinding::new("f4", JumpToSource, context),
        ],
    );
}
