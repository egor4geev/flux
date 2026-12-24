//! The marks on the track: problems, matches, changes, blocks; laid out and cached.

use flux_core::text::line_start;

use crate::Editor;
use crate::diagnostics::Severity;
use crate::model::scrollbar::{Fnv, LineMark, MarkKind};

/// Changes when anything the cached marks come from does: the text's size, the problems, the find
/// results. (Finding the lines of thousands of find results every frame would cost; this is a
/// pass over numbers.)
pub(in crate::ui::scrollbar) fn source_key(editor: &Editor) -> u64 {
    let mut key = Fnv::default();
    let text = editor.document.text();
    key.add(text.len_chars());
    key.add(text.len_lines());
    for d in editor.diagnostics.iter() {
        key.add(d.range.start);
        key.add(d.range.end);
        key.add(d.severity as usize);
    }
    key.add(usize::MAX);
    for m in &editor.search.matches {
        key.add(m.start);
    }
    key.add(editor.search.active.unwrap_or(usize::MAX));
    key.0
}

/// The marks of problems (hints aren't drawn, as in the text) and find results (one per line, and
/// the current one).
pub(in crate::ui::scrollbar) fn problem_and_match_marks(editor: &Editor) -> Vec<LineMark> {
    let text = editor.document.text();
    let len = text.len_chars();
    let line_of = |pos: usize| text.char_to_line(pos.min(len));
    let mut marks = Vec::new();
    for d in editor.diagnostics.iter() {
        if d.severity == Severity::Hint {
            continue;
        }
        let first = line_of(d.range.start);
        let last = line_of(d.range.end).max(first);
        marks.push(LineMark {
            kind: MarkKind::Problem(d.severity),
            lines: first..last + 1,
            target: d.range.start,
        });
    }
    let search = &editor.search;
    let mut previous = None;
    for (index, m) in search.matches.iter().enumerate() {
        let active = search.active == Some(index);
        let line = line_of(m.start);
        if previous == Some(line) && !active {
            continue;
        }
        previous = Some(line);
        marks.push(LineMark {
            kind: MarkKind::Match { active },
            lines: line..line + 1,
            target: m.start,
        });
    }
    marks
}

/// The Git changes of the document against HEAD, as its gutter shows them.
pub(in crate::ui::scrollbar) fn change_marks(editor: &Editor) -> Vec<LineMark> {
    let text = editor.document.text();
    let last = text.len_lines().saturating_sub(1);
    editor
        .git
        .hunks
        .iter()
        .map(|hunk| {
            let lines = hunk.new.start as usize..hunk.new.end as usize;
            LineMark {
                kind: MarkKind::Change(hunk.kind()),
                target: line_start(text, lines.start.min(last)),
                lines,
            }
        })
        .collect()
}

/// A diff side's blocks and the places where the other side has lines this one doesn't.
pub(in crate::ui::scrollbar) fn block_marks(
    decorations: &crate::diff_view::Decorations,
    text: &flux_core::Rope,
) -> Vec<LineMark> {
    let last = text.len_lines().saturating_sub(1);
    let target = |line: usize| line_start(text, line.min(last));
    let blocks = match decorations.marks.is_empty() {
        true => &decorations.lines,
        false => &decorations.marks,
    };
    blocks
        .iter()
        .map(|(lines, color)| LineMark {
            kind: MarkKind::Block(*color),
            lines: lines.clone(),
            target: target(lines.start),
        })
        .chain(
            decorations
                .boundaries
                .iter()
                .map(|&(line, color)| LineMark {
                    kind: MarkKind::Block(color),
                    lines: line..line,
                    target: target(line),
                }),
        )
        .collect()
}

/// The key of the cached line marks (computed this frame).
pub(in crate::ui::scrollbar) fn line_marks_key(editor: &Editor) -> u64 {
    editor.scrollbar.marks.as_ref().map_or(0, |marks| marks.key)
}
