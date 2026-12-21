use std::path::{Path, PathBuf};

use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use flux_plugin::api::editors::TextEdit;
use flux_plugin::api::types::{EditorInfo, Position, Range as ApiRange};
use gpui::{App, Entity};

use crate::editor::Editor;
use crate::i18n::tr;
use crate::plugins::model::store::path_text;

/// A plugin's path: absolute, or relative to the project root.
pub(crate) fn resolve(root: Option<&Path>, path: &str) -> PathBuf {
    let path = Path::new(path);
    match root {
        Some(root) if path.is_relative() => root.join(path),
        _ => path.to_path_buf(),
    }
}

/// A document as plugins see it.
pub(crate) fn editor_info(editor: &Entity<Editor>, cx: &App) -> EditorInfo {
    let read = editor.read(cx);
    EditorInfo {
        id: editor.entity_id().as_u64(),
        path: read.document().path().map(path_text),
        language: read.status_info().language,
        modified: read.document().is_modified(),
    }
}

/// The selections of a document, the primary one first; a range keeps its direction (the
/// cursor is at `end`).
pub(crate) fn selections_of(editor: &Editor) -> Vec<ApiRange> {
    let text = editor.document().text();
    let selection = editor.document().selection();
    let primary = selection.primary_index();
    let mut ranges = vec![selection.primary()];
    ranges.extend(
        selection
            .ranges()
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != primary)
            .map(|(_, range)| *range),
    );
    ranges
        .into_iter()
        .map(|range| ApiRange {
            start: to_position(text, range.anchor),
            end: to_position(text, range.head),
        })
        .collect()
}

/// A position as an offset in characters; past the end of a line — the line's end, past the last
/// line — the last line.
pub(crate) fn to_offset(text: &Rope, position: &Position) -> usize {
    let line = (position.line as usize).min(text.len_lines().saturating_sub(1));
    line_start(text, line) + (position.column as usize).min(line_len(text, line))
}

pub(crate) fn to_position(text: &Rope, offset: usize) -> Position {
    let offset = offset.min(text.len_chars());
    let line = text.char_to_line(offset);
    Position {
        line: line as u32,
        column: (offset - line_start(text, line)) as u32,
    }
}

/// A plugin's edits as offset ranges in ascending order; overlapping edits are an error.
pub(in crate::plugins) fn edit_ranges(
    text: &Rope,
    edits: &[TextEdit],
) -> Result<Vec<(std::ops::Range<usize>, String)>, String> {
    let mut ranges: Vec<(std::ops::Range<usize>, String)> = edits
        .iter()
        .map(|edit| {
            let a = to_offset(text, &edit.range.start);
            let b = to_offset(text, &edit.range.end);
            (a.min(b)..a.max(b), edit.text.clone())
        })
        .collect();
    ranges.sort_by_key(|(range, _)| (range.start, range.end));
    if ranges
        .windows(2)
        .any(|pair| pair[1].0.start < pair[0].0.end)
    {
        return Err(tr("The edits overlap").to_string());
    }
    Ok(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(line: u32, column: u32) -> Position {
        Position { line, column }
    }

    fn edit(start: (u32, u32), end: (u32, u32), text: &str) -> TextEdit {
        TextEdit {
            range: ApiRange {
                start: position(start.0, start.1),
                end: position(end.0, end.1),
            },
            text: text.into(),
        }
    }

    #[test]
    fn positions_and_offsets() {
        let text = Rope::from_str("fn main() {\n    ok\n}");
        assert_eq!(to_offset(&text, &position(1, 4)), 16);
        // Past the end of a line: its end; past the last line: the last line.
        assert_eq!(to_offset(&text, &position(1, 99)), 18);
        assert_eq!(to_offset(&text, &position(9, 0)), 19);
        assert_eq!(to_position(&text, 16), position(1, 4));
        assert_eq!(to_position(&text, 999), position(2, 1));
        // Columns count characters, not bytes.
        let text = Rope::from_str("привет\nмир");
        assert_eq!(to_offset(&text, &position(1, 2)), 9);
        assert_eq!(to_position(&text, 9), position(1, 2));
    }

    #[test]
    fn edits_are_sorted_and_must_not_overlap() {
        let text = Rope::from_str("one two three");
        let ranges = edit_ranges(
            &text,
            &[edit((0, 8), (0, 13), "3"), edit((0, 4), (0, 0), "2")],
        )
        .unwrap();
        // A backward range is turned around; the edits go in text order.
        assert_eq!(ranges, vec![(0..4, "2".into()), (8..13, "3".into())]);
        assert!(edit_ranges(&text, &[edit((0, 0), (0, 5), ""), edit((0, 4), (0, 6), "")]).is_err());
        // Two insertions at one place are fine.
        assert!(
            edit_ranges(
                &text,
                &[edit((0, 3), (0, 3), "a"), edit((0, 3), (0, 3), "b")]
            )
            .is_ok()
        );
    }

    #[test]
    fn relative_paths_are_in_the_project() {
        let root = Path::new("/p");
        assert_eq!(
            resolve(Some(root), "src/a.rs"),
            PathBuf::from("/p/src/a.rs")
        );
        assert_eq!(resolve(Some(root), "/x/b.rs"), PathBuf::from("/x/b.rs"));
        assert_eq!(resolve(None, "c.rs"), PathBuf::from("c.rs"));
    }
}
