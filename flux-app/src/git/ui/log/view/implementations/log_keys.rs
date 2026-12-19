//! The keys of the log.

use gpui::{App, KeyBinding, actions};

actions!(
    git_log,
    [
        SelectNext,
        SelectPrevious,
        ExtendNext,
        ExtendPrevious,
        PageDown,
        PageUp,
        SelectFirst,
        SelectLast,
        SelectAll,
        CopyHash,
        OpenDiff,
        FocusSearch,
        ToggleBranches,
        ResetFilters,
        Refresh,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("GitLog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("shift-down", ExtendNext, context),
            KeyBinding::new("shift-up", ExtendPrevious, context),
            KeyBinding::new("pagedown", PageDown, context),
            KeyBinding::new("pageup", PageUp, context),
            KeyBinding::new("home", SelectFirst, context),
            KeyBinding::new("end", SelectLast, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-c", CopyHash, context),
            KeyBinding::new("enter", OpenDiff, context),
            KeyBinding::new("cmd-d", OpenDiff, context),
            KeyBinding::new("cmd-f", FocusSearch, context),
        ],
    );
}
