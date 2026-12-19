//! The preview's keys, and the files it is for.

use std::path::Path;

use gpui::{App, KeyBinding, actions};

actions!(
    markdown,
    [
        /// The Markdown file as text only.
        EditorOnly,
        /// The text and the preview side by side.
        EditorAndPreview,
        /// The preview only.
        PreviewOnly,
        /// The preview a little up (↑ in Preview Only).
        ScrollUp,
        /// The preview a little down (↓).
        ScrollDown,
        /// The preview a screen up (Page Up, ⇧Space).
        ScrollPageUp,
        /// The preview a screen down (Page Down, Space).
        ScrollPageDown,
        /// The top of the preview (⌘↑, Home).
        ScrollToTop,
        /// The end of the preview (⌘↓, End).
        ScrollToBottom
    ]
);

/// The key context of the editor in Preview Only: no editing keys, the preview's scrolling.
pub(in crate::editor::ui::markdown_preview) const CONTEXT: &str = "MarkdownPreview";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("up", ScrollUp, context),
            KeyBinding::new("down", ScrollDown, context),
            KeyBinding::new("pageup", ScrollPageUp, context),
            KeyBinding::new("pagedown", ScrollPageDown, context),
            KeyBinding::new("shift-space", ScrollPageUp, context),
            KeyBinding::new("space", ScrollPageDown, context),
            KeyBinding::new("cmd-up", ScrollToTop, context),
            KeyBinding::new("home", ScrollToTop, context),
            KeyBinding::new("cmd-down", ScrollToBottom, context),
            KeyBinding::new("end", ScrollToBottom, context),
            KeyBinding::new("cmd-s", crate::editor::Save, context),
        ],
    );
}

/// A Markdown file, by its extension.
pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["md", "markdown", "mdown", "mkd", "mkdn"]
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_files_by_extension() {
        assert!(is_markdown(Path::new("README.md")));
        assert!(is_markdown(Path::new("notes.MARKDOWN")));
        assert!(!is_markdown(Path::new("main.rs")));
        assert!(!is_markdown(Path::new("Makefile")));
    }
}
