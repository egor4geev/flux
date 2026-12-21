use gpui::{App, Context, Div, InteractiveElement, KeyBinding, actions};

use crate::editor::Editor;
use crate::editor::ui::editor_menu::show_at_caret;

actions!(
    editor_menu,
    [
        /// ⇧F10: the context menu at the caret.
        ShowContextMenu,
        /// The active file's absolute path to the clipboard.
        CopyAbsolutePath,
        /// The active file's path from the project root.
        CopyPathFromRoot,
        /// The active file's name.
        CopyFileName,
        /// `src/main.rs:12`: the active file and the caret's line.
        CopyReference,
        /// The active file in the Finder.
        RevealInFinder,
        /// A new terminal in the active file's folder.
        OpenInTerminal,
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new(
            "shift-f10",
            ShowContextMenu,
            Some("Editor"),
        )],
    );
}

/// The editor's handlers: ⇧F10 (a preview never has the focus).
pub fn actions(root: Div, _editor: &Editor, cx: &mut Context<Editor>) -> Div {
    root.on_action(
        cx.listener(|editor, _: &ShowContextMenu, window, cx| show_at_caret(editor, window, cx)),
    )
}
