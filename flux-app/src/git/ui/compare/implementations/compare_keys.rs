//! The keys of the compare dialog.

use gpui::{App, KeyBinding, actions};

actions!(
    compare_dialog,
    [
        SelectNext,
        SelectPrevious,
        FocusFiles,
        FocusCommits,
        SwitchTab,
        OpenDiff,
        Dismiss
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("CompareDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("right", FocusFiles, context),
            KeyBinding::new("left", FocusCommits, context),
            KeyBinding::new("tab", SwitchTab, context),
            KeyBinding::new("enter", OpenDiff, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
