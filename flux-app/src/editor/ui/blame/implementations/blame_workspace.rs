//! The window's actions: the history of a selection.

use std::path::PathBuf;

use flux_core::text::line_start;
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity};

use crate::editor::Editor;
use crate::editor::ui::blame::toggle;
use crate::git;
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- The window's actions ---

/// The window-level actions: `Annotate`, `ShowFileHistory`, `ShowSelectionHistory`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(
        |this, _: &git::Annotate, _, cx| match this.active_editor() {
            Some(editor) => editor.update(cx, toggle),
            None => this.show_message(tr("Open a file to annotate it").into(), cx),
        },
    ))
    .on_action(cx.listener(
        |this, _: &git::ShowFileHistory, window, cx| match this.active_path(cx) {
            Some(path) => {
                window.dispatch_action(Box::new(git::ShowHistory { path, lines: None }), cx)
            }
            None => this.show_message(tr("Open a file to see its history").into(), cx),
        },
    ))
    .on_action(
        cx.listener(|this, _: &git::ShowSelectionHistory, window, cx| {
            let Some(editor) = this.active_editor() else {
                return this.show_message(tr("Open a file to see its history").into(), cx);
            };
            match selection_history(&editor, cx) {
                Ok(action) => window.dispatch_action(Box::new(action), cx),
                Err(message) => this.show_message(message.into(), cx),
            }
        }),
    )
}

/// The history of the lines the primary selection covers (1-based, within the file as HEAD has it).
fn selection_history(editor: &Entity<Editor>, cx: &App) -> Result<git::ShowHistory, &'static str> {
    let editor = editor.read(cx);
    let path = editor
        .document
        .path()
        .map(PathBuf::from)
        .ok_or_else(|| tr("Open a file to see its history"))?;
    let text = editor.document.text();
    let range = editor.document.selection().primary();
    let (from, to) = (range.from(), range.to());
    let start = text.char_to_line(from);
    let mut end = text.char_to_line(to);
    // A selection that ends at the start of a line doesn't take that line.
    if end > start && line_start(text, end) == to {
        end -= 1;
    }
    let (start, end) = clamp_lines(start as u32 + 1, end as u32 + 1, editor.git.base.as_deref())
        .ok_or_else(|| tr("The selected lines aren’t in the last commit"))?;
    Ok(git::ShowHistory {
        path,
        lines: Some((start, end)),
    })
}

/// Lines `start..=end` (1-based) cut to the file as HEAD has it (`base`; unknown — as they are);
/// `None` — none of them is there.
fn clamp_lines(start: u32, end: u32, base: Option<&str>) -> Option<(u32, u32)> {
    let Some(base) = base else {
        return Some((start, end));
    };
    let count = base.lines().count().max(1) as u32;
    (start <= count).then(|| (start, end.min(count)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_history_stays_within_the_committed_file() {
        assert_eq!(clamp_lines(2, 9, Some("a\nb\nc\n")), Some((2, 3)));
        assert_eq!(clamp_lines(5, 9, Some("a\nb\n")), None);
        assert_eq!(clamp_lines(5, 9, None), Some((5, 9)));
    }
}
