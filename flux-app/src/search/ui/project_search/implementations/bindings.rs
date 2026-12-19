use gpui::{App, KeyBinding, actions};

actions!(
    project_search,
    [
        Toggle,
        Close,
        SelectNextMatch,
        SelectPreviousMatch,
        SelectNextPage,
        SelectPreviousPage,
        OpenMatch,
        FocusEditor,
        ToggleCaseSensitive,
        ToggleWholeWord,
        ToggleRegex,
    ]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new("cmd-shift-f", Toggle, Some("Workspace"))],
    );
    // The window context encloses the query field, so the arrow keys and Enter work right while
    // typing.
    let context = Some("ProjectSearch");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNextMatch, context),
            KeyBinding::new("up", SelectPreviousMatch, context),
            KeyBinding::new("pagedown", SelectNextPage, context),
            KeyBinding::new("pageup", SelectPreviousPage, context),
            KeyBinding::new("enter", OpenMatch, context),
            KeyBinding::new("cmd-enter", OpenMatch, context),
            KeyBinding::new("escape", Close, context),
            KeyBinding::new("alt-cmd-c", ToggleCaseSensitive, context),
            KeyBinding::new("alt-cmd-w", ToggleWholeWord, context),
            KeyBinding::new("alt-cmd-r", ToggleRegex, context),
        ],
    );
}
