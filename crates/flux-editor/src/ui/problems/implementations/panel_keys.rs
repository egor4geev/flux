//! The keys of the Problems panel.

use gpui::{App, KeyBinding, actions};

use crate::diagnostics::{NextProblem, PreviousProblem};

actions!(
    problems,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        JumpToSource,
        ShowActions,
        CopyMessage,
        FocusEditor,
        Hide,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("Problems");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("home", SelectFirst, context),
            KeyBinding::new("end", SelectLast, context),
            KeyBinding::new("enter", JumpToSource, context),
            KeyBinding::new("cmd-down", JumpToSource, context),
            KeyBinding::new("alt-enter", ShowActions, context),
            KeyBinding::new("cmd-c", CopyMessage, context),
            KeyBinding::new("f2", NextProblem, context),
            KeyBinding::new("shift-f2", PreviousProblem, context),
            KeyBinding::new("escape", FocusEditor, context),
            KeyBinding::new("shift-escape", Hide, context),
        ],
    );
}
