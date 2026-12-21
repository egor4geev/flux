//! History of a selection in an open editor.

use std::path::PathBuf;

use flux_core::text::line_start;
use flux_git_store::actions as git;
use gpui::{App, Entity};

use crate::editor::Editor;
use crate::editor::model::blame::clamp_lines;
use crate::i18n::tr;

/// The history of the lines the primary selection covers (1-based, within the file as HEAD has it).
pub fn selection_history(
    editor: &Entity<Editor>,
    cx: &App,
) -> Result<git::ShowHistory, &'static str> {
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
