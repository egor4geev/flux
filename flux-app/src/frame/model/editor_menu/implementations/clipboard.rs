use std::path::{Path, PathBuf};

use gpui::{ClipboardItem, Context};

use crate::agents::actions;
use crate::workspace::Workspace;

/// `src/main.rs:12`: the file as from the project root and the line (1-based).
pub(in crate::frame::model::editor_menu) fn reference(
    path: &Path,
    root: Option<&Path>,
    line: usize,
) -> String {
    format!("{}:{line}", actions::cli_path(path, root))
}

/// Copies what `text` makes of the active document's path, the project root and the caret's line.
pub(in crate::frame::model::editor_menu) fn copy(
    workspace: &mut Workspace,
    cx: &mut Context<Workspace>,
    text: impl FnOnce(&Path, Option<&Path>, Option<usize>) -> Option<String>,
) {
    let Some(path) = workspace.active_path(cx) else {
        return;
    };
    let line = workspace.active_editor().map(|editor| {
        let editor = editor.read(cx);
        let text = editor.document().text();
        let head = editor
            .document()
            .selection()
            .primary()
            .head
            .min(text.len_chars());
        text.char_to_line(head) + 1
    });
    let root: Option<PathBuf> = workspace.root().map(Path::to_path_buf);
    if let Some(text) = text(&path, root.as_deref(), line) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_relative_with_the_line() {
        assert_eq!(
            reference(Path::new("/p/src/a.rs"), Some(Path::new("/p")), 12),
            "src/a.rs:12"
        );
    }
}
