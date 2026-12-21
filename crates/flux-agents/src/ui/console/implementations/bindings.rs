use gpui::{App, KeyBinding, NoAction, actions};

use crate::ui::console::{AnswerOption, MAX_OPTIONS};

pub(in crate::ui::console) const CONTEXT: &str = "ClaudeConsole";
pub(in crate::ui::console) const EDIT_CONTEXT: &str = "ClaudeConsoleFolderEdit";

actions!(
    claude_console,
    [
        /// ↑: the previous row.
        SelectPrevious,
        /// ↓: the next row.
        SelectNext,
        /// ←: collapse an open folder/history/subagents or jump to parent.
        CollapseOrParent,
        /// →: expand a collapsed folder/history/subagents or jump to first child.
        ExpandOrChild,
        /// ↵: open the selected session or toggle the selected folder/history row.
        OpenSelected,
        /// F2: rename the selected folder or session.
        RenameSelected,
        /// ⌘⌫: the selected active session leaves "Now" (its process stops) for the history.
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
        /// Esc: from folder edit or filter back to the list, from the list to the editor.
        Leave,
        /// ↵ inside the inline folder name input.
        ConfirmFolderEdit,
        /// Esc inside the inline folder name input.
        CancelFolderEdit,
        /// Folder context menu: create a new session bound to the selected folder.
        NewSessionInSelectedFolder,
        /// Folder context menu: delete the selected folder (chats return to root).
        DeleteSelectedFolder,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    let list = Some("ClaudeConsole && !editing");
    let edit = Some(EDIT_CONTEXT);
    let input = Some("ClaudeConsole > TextInput");
    let mut bindings = vec![
        KeyBinding::new("up", SelectPrevious, list),
        KeyBinding::new("down", SelectNext, list),
        KeyBinding::new("left", CollapseOrParent, list),
        KeyBinding::new("right", ExpandOrChild, list),
        KeyBinding::new("enter", OpenSelected, list),
        KeyBinding::new("f2", RenameSelected, list),
        KeyBinding::new("cmd-backspace", CloseSelected, list),
        KeyBinding::new("shift-f10", ShowMenu, list),
        KeyBinding::new("cmd-enter", NextQuestion, list),
        KeyBinding::new("cmd-f", FocusFilter, context),
        KeyBinding::new("escape", Leave, context),
        KeyBinding::new("enter", ConfirmFolderEdit, edit),
        KeyBinding::new("escape", CancelFolderEdit, edit),
        // Prevent F2 inside the filter input from triggering row rename.
        KeyBinding::new("f2", NoAction, input),
    ];
    for digit in 1..=MAX_OPTIONS {
        let key = digit.to_string();
        bindings.push(KeyBinding::new(&key, AnswerOption(digit - 1), list));
        // Typed into a TextInput, a digit is a digit.
        bindings.push(KeyBinding::new(&key, NoAction, input));
    }
    flux_base::keymap::bind_keys(cx, bindings);
}
