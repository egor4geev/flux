use gpui::{App, KeyBinding, NoAction, actions};

use crate::agents::ui::console::{AnswerOption, MAX_OPTIONS};

pub(in crate::agents::ui::console) const CONTEXT: &str = "ClaudeConsole";

actions!(
    claude_console,
    [
        /// ↑: the previous row.
        SelectPrevious,
        /// ↓: the next row.
        SelectNext,
        /// ↵: the selected session's chat in its editor tab.
        OpenSelected,
        /// F2: renames the selected session.
        RenameSelected,
        /// ⌘⌫: the selected session leaves "Now" (its process stops) for the history.
        CloseSelected,
        /// The selected session to the archive, out of the history (from the archive: back).
        ArchiveSelected,
        /// The selected session goes on in the terminal CLI.
        OpenSelectedInTerminal,
        /// Stops the selected session's running turn.
        StopSelected,
        /// ⇧F10: the selected row's menu.
        ShowMenu,
        /// ⌘F: the filter of "All" (the group opens).
        FocusFilter,
        /// ⌘↵: Next / Send on the selected session's question card (several answers).
        NextQuestion,
        /// Esc: from the filter back to the list, from the list to the editor.
        Leave,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    let mut bindings = vec![
        KeyBinding::new("up", SelectPrevious, context),
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("enter", OpenSelected, context),
        KeyBinding::new("f2", RenameSelected, context),
        KeyBinding::new("cmd-backspace", CloseSelected, context),
        KeyBinding::new("shift-f10", ShowMenu, context),
        KeyBinding::new("cmd-f", FocusFilter, context),
        KeyBinding::new("cmd-enter", NextQuestion, context),
        KeyBinding::new("escape", Leave, context),
    ];
    for digit in 1..=MAX_OPTIONS {
        let key = digit.to_string();
        bindings.push(KeyBinding::new(&key, AnswerOption(digit - 1), context));
        // Typed into the filter, a digit is a digit.
        bindings.push(KeyBinding::new(
            &key,
            NoAction,
            Some("ClaudeConsole > TextInput"),
        ));
    }
    crate::base::keymap::bind_keys(cx, bindings);
}
