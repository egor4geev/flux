//! The keys of the completion menu.

use gpui::{App, KeyBinding, actions};

actions!(editor, [ShowCompletions]);

actions!(
    completion,
    [
        SelectNext,
        SelectPrevious,
        SelectNextPage,
        SelectPreviousPage,
        ConfirmInsert,
        ConfirmReplace,
        Dismiss,
    ]
);

/// The menu's keys win over the editor's (same context depth, bound later) only while it shows.
const MENU_CONTEXT: &str = "Editor && showing_completions";

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("ctrl-space", ShowCompletions, Some("Editor")),
            KeyBinding::new("down", SelectNext, Some(MENU_CONTEXT)),
            KeyBinding::new("up", SelectPrevious, Some(MENU_CONTEXT)),
            KeyBinding::new("ctrl-n", SelectNext, Some(MENU_CONTEXT)),
            KeyBinding::new("ctrl-p", SelectPrevious, Some(MENU_CONTEXT)),
            KeyBinding::new("pagedown", SelectNextPage, Some(MENU_CONTEXT)),
            KeyBinding::new("pageup", SelectPreviousPage, Some(MENU_CONTEXT)),
            KeyBinding::new("enter", ConfirmInsert, Some(MENU_CONTEXT)),
            KeyBinding::new("tab", ConfirmReplace, Some(MENU_CONTEXT)),
            KeyBinding::new("escape", Dismiss, Some(MENU_CONTEXT)),
        ],
    );
}
