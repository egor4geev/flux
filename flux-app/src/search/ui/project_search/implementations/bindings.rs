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
        SelectFirstMatch,
        SelectLastMatch,
        /// From the query to the file mask and back.
        NextField,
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
            KeyBinding::new("home", SelectFirstMatch, Some("ProjectSearch > TextInput")),
            KeyBinding::new("end", SelectLastMatch, Some("ProjectSearch > TextInput")),
            KeyBinding::new("tab", NextField, Some("ProjectSearch > TextInput")),
            KeyBinding::new("shift-tab", NextField, Some("ProjectSearch > TextInput")),
            KeyBinding::new("enter", OpenMatch, context),
            KeyBinding::new("cmd-enter", OpenMatch, context),
            KeyBinding::new("escape", Close, context),
            KeyBinding::new("alt-cmd-c", ToggleCaseSensitive, context),
            KeyBinding::new("alt-cmd-w", ToggleWholeWord, context),
            KeyBinding::new("alt-cmd-r", ToggleRegex, context),
        ],
    );
}
