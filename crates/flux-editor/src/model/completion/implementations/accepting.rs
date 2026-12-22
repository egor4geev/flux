//! Accepting an item: its edits at every cursor, snippets expanded.

use std::ops::Range;

use flux_core::text::indentation;
use flux_core::{Assoc, ChangeSet, Range as Cursor, Rope, Selection, Transaction};
use flux_lsp::snippet::Snippet;

use crate::model::completion::{ItemEdit, Mode, Origin, SnippetSession, Target, word_end};

#[cfg(test)]
fn accept(
    edit: &ItemEdit,
    snippet: Option<Snippet>,
    additional: &[(Range<usize>, String)],
    mode: Mode,
    target: &Target,
) -> Transaction {
    accept_with_session(edit, snippet, additional, mode, target).0
}

/// The transaction that accepts an item, plus a [`SnippetSession`] when the accepted snippet has
/// more than one tab stop (`$1` → `$2` → `$0`). The edit replaces its range around the primary
/// cursor (mapped to the current text; it always covers what was typed since the request); the
/// other empty cursors get the same completion if the same text surrounds them. Additional edits
/// that overlap a completion are dropped. The cursor goes to the first tab stop of the snippet, or
/// after the inserted text.
pub fn accept_with_session(
    edit: &ItemEdit,
    snippet: Option<Snippet>,
    additional: &[(Range<usize>, String)],
    mode: Mode,
    target: &Target,
) -> (Transaction, Option<SnippetSession>) {
    let text = target.text;
    let primary_index = target.selection.primary_index();
    let cursor = target.selection.primary().head;
    let range = match mode {
        Mode::Insert => &edit.insert,
        Mode::Replace => &edit.replace,
    };
    let (start, end) = match range {
        Some(range) => (
            target.origin.map(range.start, Assoc::Before),
            target.origin.map(range.end, Assoc::After),
        ),
        None => (
            target.word_start,
            match mode {
                Mode::Insert => cursor,
                Mode::Replace => word_end(text, cursor),
            },
        ),
    };
    let (start, end) = (start.min(cursor), end.max(cursor));

    let (body, tabstops, indent_unit) = match snippet {
        Some(snippet) => (snippet.text, snippet.tabstops, target.indent_unit),
        None => (edit.text.clone(), Vec::new(), "\t"),
    };
    let indent = if edit.adjust_indentation {
        indentation(text, text.char_to_line(start))
    } else {
        String::new()
    };
    let (body, tabstops) = expand(&body, &tabstops, &indent, indent_unit, target.line_ending);
    let kept = collect_edits(target, start, end, &body, additional);

    // Edits that change nothing are left out (accepting a word typed in full).
    let mut placed = vec![None; target.selection.len()];
    let mut changes = Vec::new();
    let mut delta = 0isize;
    for (range, new_text, owner) in &kept {
        if let Some(i) = owner {
            placed[*i] = Some(range.start.saturating_add_signed(delta));
        }
        let old_len = range.end - range.start;
        delta += new_text.chars().count() as isize - old_len as isize;
        if text.slice(range.clone()) != new_text.as_str() {
            changes.push((range.start, range.end, Some(new_text.clone())));
        }
    }
    let changes = ChangeSet::from_changes(text.len_chars(), changes);
    let body_len = body.chars().count();
    let ranges = target
        .selection
        .ranges()
        .iter()
        .zip(&placed)
        .map(|(range, placed)| match placed {
            Some(at) => match tabstops.first() {
                Some(stop) => Cursor::new(at + stop.start, at + stop.end),
                None => Cursor::point(at + body_len),
            },
            None => range.map(&changes),
        })
        .collect();
    let session = SnippetSession::new(&placed, primary_index, &tabstops);
    let tx = Transaction::new(changes).with_selection(Selection::new(ranges, primary_index));
    (tx, session)
}

/// Collects and deduplicates completion edits across matching cursors plus non-overlapping
/// additional edits.
fn collect_edits(
    target: &Target,
    start: usize,
    end: usize,
    body: &str,
    additional: &[(Range<usize>, String)],
) -> Vec<(Range<usize>, String, Option<usize>)> {
    let text = target.text;
    let primary_index = target.selection.primary_index();
    let cursor = target.selection.primary().head;
    let mut edits: Vec<(Range<usize>, String, Option<usize>)> = Vec::new();
    let (before, after) = (cursor - start, end - cursor);
    let prefix = text.slice(start..cursor);
    let suffix = text.slice(cursor..end);
    for (i, range) in target.selection.ranges().iter().enumerate() {
        if i == primary_index {
            edits.push((start..end, body.to_string(), Some(i)));
            continue;
        }
        let at = range.head;
        let same_word = range.is_empty()
            && at >= before
            && at + after <= text.len_chars()
            && text.slice(at - before..at) == prefix
            && text.slice(at..at + after) == suffix;
        if same_word {
            edits.push((at - before..at + after, body.to_string(), Some(i)));
        }
    }
    for (range, new_text) in additional {
        let from = target.origin.map(range.start, Assoc::After);
        let to = target.origin.map(range.end, Assoc::Before).max(from);
        let (new_text, _) = expand(new_text, &[], "", "\t", target.line_ending);
        edits.push((from..to, new_text, None));
    }
    edits.sort_by_key(|(range, _, owner)| (range.start, range.end, owner.is_none()));
    let mut kept: Vec<(Range<usize>, String, Option<usize>)> = Vec::new();
    for edit in edits {
        match kept.last_mut() {
            Some(last) if edit.0.start < last.0.end => {
                // A completion wins over an additional edit; otherwise the earlier one stays.
                if last.2.is_none() && edit.2.is_some() {
                    *last = edit;
                }
            }
            _ => kept.push(edit),
        }
    }
    kept
}

/// Additional edits that arrived after the item was accepted, mapped to the current text; `None`
/// if nothing is left to change.
pub fn additional_transaction(
    text: &Rope,
    edits: &[(Range<usize>, String)],
    origin: &Origin,
    line_ending: &str,
) -> Option<Transaction> {
    let mut mapped: Vec<(usize, usize, Option<String>)> = edits
        .iter()
        .map(|(range, new_text)| {
            let from = origin.map(range.start, Assoc::After);
            let to = origin.map(range.end, Assoc::Before).max(from);
            let (new_text, _) = expand(new_text, &[], "", "\t", line_ending);
            (from, to, Some(new_text))
        })
        .collect();
    mapped.sort_by_key(|(from, to, _)| (*from, *to));
    let mut end = 0;
    mapped.retain(|(from, to, _)| {
        let keep = *from >= end;
        end = end.max(*to);
        keep
    });
    (!mapped.is_empty()).then(|| Transaction::change(text, mapped))
}

/// Detects the file's single indentation step from its leading whitespace: `"\t"` if tab-indented,
/// otherwise spaces matching the detected step (or `default_spaces` spaces, matching Tab, when the
/// file has no indentation yet).
pub fn detect_indent_unit(text: &Rope, default_spaces: usize) -> String {
    let mut tab_lines = 0usize;
    let mut space_lines = 0usize;
    let mut prev_spaces = 0usize;
    let mut counts = [0usize; 9];
    for line in text.lines().take(200) {
        let mut chars = line.chars();
        match chars.next() {
            Some('\t') => {
                tab_lines += 1;
                prev_spaces = 0;
            }
            Some(' ') => {
                let mut width = 1usize;
                let mut rest_empty = true;
                for c in chars {
                    if c == ' ' {
                        width += 1;
                    } else {
                        rest_empty = c == '\n' || c == '\r';
                        break;
                    }
                }
                if rest_empty {
                    continue;
                }
                // Single-space leading lines are usually ` *` doc-comment continuations, not indent.
                if width >= 2 {
                    space_lines += 1;
                    let delta = width.abs_diff(prev_spaces);
                    if (2..=8).contains(&delta) {
                        counts[delta] += 1;
                    } else if (2..=8).contains(&width) {
                        counts[width] += 1;
                    }
                    prev_spaces = width;
                }
            }
            Some('\n' | '\r') | None => {}
            Some(_) => prev_spaces = 0,
        }
    }
    if tab_lines > 0 && tab_lines >= space_lines {
        return "\t".to_string();
    }
    let width = if space_lines == 0 {
        default_spaces
    } else {
        counts
            .iter()
            .enumerate()
            .skip(2)
            .max_by(|(w1, c1), (w2, c2)| c1.cmp(c2).then_with(|| w2.cmp(w1)))
            .filter(|(_, count)| **count > 0)
            .map_or(default_spaces, |(width, _)| width)
    };
    " ".repeat(width.max(1))
}

/// Text as inserted: `\t` expands to `indent_unit` (the file's indentation step), after each line
/// break comes `indent` (the indentation of the line the completion goes into), and line breaks
/// become the document's. Tab stops (character ranges) move with the text.
fn expand(
    text: &str,
    tabstops: &[Range<usize>],
    indent: &str,
    indent_unit: &str,
    line_ending: &str,
) -> (String, Vec<Range<usize>>) {
    if !text.contains('\n') && (!text.contains('\t') || indent_unit == "\t") {
        return (text.to_string(), tabstops.to_vec());
    }
    let mut expanded = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len() + 1);
    let mut position = 0;
    let indent_unit_chars = indent_unit.chars().count();
    let newline_chars = line_ending.chars().count() + indent.chars().count();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        offsets.push(position);
        match c {
            // A CRLF of the server's is one line break.
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                expanded.push_str(line_ending);
                expanded.push_str(indent);
                position += newline_chars;
            }
            '\t' => {
                expanded.push_str(indent_unit);
                position += indent_unit_chars;
            }
            c => {
                expanded.push(c);
                position += 1;
            }
        }
    }
    offsets.push(position);
    let at = |i: usize| offsets[i.min(offsets.len() - 1)];
    let tabstops = tabstops
        .iter()
        .map(|stop| at(stop.start)..at(stop.end))
        .collect();
    (expanded, tabstops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{
        CompletionItem, CompletionTextEdit, InsertReplaceEdit, InsertTextFormat, Position, TextEdit,
    };

    fn target<'a>(
        text: &'a Rope,
        selection: &'a Selection,
        word_start: usize,
        origin: &'a Origin,
    ) -> Target<'a> {
        Target {
            text,
            selection,
            word_start,
            origin,
            indent_unit: "    ",
            line_ending: "\n",
        }
    }

    /// Applies a transaction: the text and the selection ranges after it.
    fn applied(text: &Rope, tx: Transaction) -> (String, Vec<(usize, usize)>) {
        let mut text = text.clone();
        tx.changes.apply(&mut text);
        let selection = tx.selection.unwrap();
        let ranges = selection.iter().map(|r| (r.anchor, r.head)).collect();
        (text.to_string(), ranges)
    }

    fn text_edit(start: u32, end: u32, new_text: &str) -> CompletionTextEdit {
        CompletionTextEdit::Edit(TextEdit {
            range: flux_lsp::lsp_types::Range::new(Position::new(0, start), Position::new(0, end)),
            new_text: new_text.to_string(),
        })
    }

    #[test]
    fn accepting_replaces_what_was_typed_after_the_request() {
        // Requested at "v.pu|"; then "s" was typed: "v.pus|".
        let request = Rope::from_str("v.pu");
        let typed = ChangeSet::from_changes(4, [(4, 4, Some("s".to_string()))]);
        let origin = Origin {
            text: request.clone(),
            changes: vec![typed],
        };
        let text = Rope::from_str("v.pus");
        let selection = Selection::point(5);
        let mut lsp = CompletionItem {
            label: "push".into(),
            text_edit: Some(text_edit(2, 4, "push($1)$0")),
            insert_text_format: Some(InsertTextFormat::SNIPPET),
            ..Default::default()
        };
        let edit = ItemEdit::new(&lsp, &request);
        assert_eq!(edit.insert, Some(2..4));
        let snippet = Snippet {
            text: "push()".into(),
            tabstops: vec![5..5, 6..6],
        };
        let tx = accept(
            &edit,
            Some(snippet),
            &[],
            Mode::Insert,
            &target(&text, &selection, 2, &origin),
        );
        assert_eq!(applied(&text, tx), ("v.push()".into(), vec![(7, 7)]));

        // A plain item without an edit replaces the word up to the cursor (Enter) or the whole
        // word (Tab).
        lsp.text_edit = None;
        lsp.insert_text_format = None;
        lsp.insert_text = Some("pushed".into());
        let edit = ItemEdit::new(&lsp, &request);
        let text = Rope::from_str("v.pus_rest;");
        let tx = accept(
            &edit,
            None,
            &[],
            Mode::Insert,
            &target(&text, &selection, 2, &origin),
        );
        assert_eq!(applied(&text, tx).0, "v.pushed_rest;");
        let tx = accept(
            &edit,
            None,
            &[],
            Mode::Replace,
            &target(&text, &selection, 2, &origin),
        );
        assert_eq!(applied(&text, tx), ("v.pushed;".into(), vec![(8, 8)]));
    }

    #[test]
    fn insert_and_replace_ranges_follow_the_key() {
        let origin = Origin::new(Rope::from_str("fobar"));
        let lsp = CompletionItem {
            label: "foo".into(),
            text_edit: Some(CompletionTextEdit::InsertAndReplace(InsertReplaceEdit {
                new_text: "foo".into(),
                insert: flux_lsp::lsp_types::Range::new(Position::new(0, 0), Position::new(0, 2)),
                replace: flux_lsp::lsp_types::Range::new(Position::new(0, 0), Position::new(0, 5)),
            })),
            ..Default::default()
        };
        let text = Rope::from_str("fobar");
        let edit = ItemEdit::new(&lsp, &text);
        let selection = Selection::point(2);
        let insert = accept(
            &edit,
            None,
            &[],
            Mode::Insert,
            &target(&text, &selection, 0, &origin),
        );
        assert_eq!(applied(&text, insert).0, "foobar");
        let replace = accept(
            &edit,
            None,
            &[],
            Mode::Replace,
            &target(&text, &selection, 0, &origin),
        );
        assert_eq!(applied(&text, replace).0, "foo");
    }

    #[test]
    fn additional_edits_go_in_the_same_step_and_overlaps_are_dropped() {
        let text = Rope::from_str("fn main() {\n    HashM\n}\n");
        let origin = Origin::new(text.clone());
        let selection = Selection::point(21);
        let lsp = CompletionItem {
            label: "HashMap".into(),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range: flux_lsp::lsp_types::Range::new(Position::new(1, 4), Position::new(1, 9)),
                new_text: "HashMap".into(),
            })),
            ..Default::default()
        };
        let edit = ItemEdit::new(&lsp, &text);
        let import = (0..0, "use std::collections::HashMap;\n".to_string());
        // Overlaps the completion: dropped.
        let bad = (18..20, "x".to_string());
        let tx = accept(
            &edit,
            None,
            &[import, bad],
            Mode::Insert,
            &target(&text, &selection, 16, &origin),
        );
        let (result, ranges) = applied(&text, tx);
        assert_eq!(
            result,
            "use std::collections::HashMap;\nfn main() {\n    HashMap\n}\n"
        );
        assert_eq!(ranges, [(54, 54)]);
    }

    #[test]
    fn other_cursors_with_the_same_word_get_the_completion() {
        // Three cursors after "ve"; the middle one has "xe" before it.
        let text = Rope::from_str("ve\nxe\nve\n");
        let origin = Origin::new(text.clone());
        let selection = Selection::new(
            vec![Cursor::point(2), Cursor::point(5), Cursor::point(8)],
            2,
        );
        let lsp = CompletionItem {
            label: "vec".into(),
            ..Default::default()
        };
        let edit = ItemEdit::new(&lsp, &text);
        let tx = accept(
            &edit,
            None,
            &[],
            Mode::Insert,
            &target(&text, &selection, 6, &origin),
        );
        let (result, ranges) = applied(&text, tx);
        assert_eq!(result, "vec\nxe\nvec\n");
        assert_eq!(ranges, [(3, 3), (6, 6), (10, 10)]);
    }

    #[test]
    fn multiline_snippets_continue_the_indentation() {
        let (text, stops) = expand("if x {\n\t$0\n}", &[8..8, 9..10], "    ", "\t", "\n");
        assert_eq!(text, "if x {\n    \t$0\n    }");
        assert_eq!(stops, [12..12, 13..14]);
        let (text, stops) = expand("if x {\n\t$0\n}", &[8..8, 9..10], "    ", "    ", "\n");
        assert_eq!(text, "if x {\n        $0\n    }");
        assert_eq!(stops, [15..15, 16..17]);
        let (text, stops) = expand("a\r\nb", &[0..1, 3..4], "", "    ", "\r\n");
        assert_eq!(text, "a\r\nb");
        assert_eq!(stops, [0..1, 3..4]);
        // Without line breaks or tabs, nothing changes.
        let stops = [0..1, 1..2];
        assert_eq!(
            expand("abc", &stops, "  ", "  ", "\r\n"),
            ("abc".into(), stops.to_vec())
        );
        // Single-line tab also expands to the file's indent unit.
        assert_eq!(
            expand("\tx", &[1..2, 2..2], "", "  ", "\n"),
            ("  x".into(), vec![2..3, 3..3])
        );
    }

    #[test]
    fn snippet_tabs_expand_to_file_indentation_for_spaces_and_tabs() {
        // Emmet `ul>li*3` snippet uses `\t` for nested lines.
        let parsed =
            flux_lsp::snippet::parse("<ul>\n\t<li>$1</li>\n\t<li>$2</li>\n\t<li>$3</li>\n</ul>");
        let space_file = Rope::from_str("<div>\n  ul>li*3\n</div>\n");
        let indent_unit = detect_indent_unit(&space_file, 4);
        assert_eq!(indent_unit, "  ");
        let origin = Origin::new(space_file.clone());
        let selection = Selection::point(15);
        let lsp = CompletionItem {
            label: "ul>li*3".into(),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range: flux_lsp::lsp_types::Range::new(Position::new(1, 2), Position::new(1, 9)),
                new_text: "<ul>\n\t<li>$1</li>\n\t<li>$2</li>\n\t<li>$3</li>\n</ul>".into(),
            })),
            insert_text_format: Some(InsertTextFormat::SNIPPET),
            ..Default::default()
        };
        let edit = ItemEdit::new(&lsp, &space_file);
        let t = Target {
            text: &space_file,
            selection: &selection,
            word_start: 8,
            origin: &origin,
            indent_unit: &indent_unit,
            line_ending: "\n",
        };
        let tx = accept(&edit, Some(parsed.clone()), &[], Mode::Insert, &t);
        let (result, ranges) = applied(&space_file, tx);
        assert_eq!(
            result,
            "<div>\n  <ul>\n    <li></li>\n    <li></li>\n    <li></li>\n  </ul>\n</div>\n"
        );
        // Primary cursor lands inside the first `<li>|</li>` (index 21).
        assert_eq!(&result[ranges[0].0..ranges[0].0 + 5], "</li>");

        // Same snippet in a tab-indented file keeps tabs.
        let tab_file = Rope::from_str("<div>\n\tul>li*3\n</div>\n");
        let tab_indent = detect_indent_unit(&tab_file, 4);
        assert_eq!(tab_indent, "\t");
        let origin = Origin::new(tab_file.clone());
        let selection = Selection::point(14);
        let lsp_tab = CompletionItem {
            label: "ul>li*3".into(),
            text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                range: flux_lsp::lsp_types::Range::new(Position::new(1, 1), Position::new(1, 8)),
                new_text: "<ul>\n\t<li>$1</li>\n\t<li>$2</li>\n\t<li>$3</li>\n</ul>".into(),
            })),
            insert_text_format: Some(InsertTextFormat::SNIPPET),
            ..Default::default()
        };
        let edit = ItemEdit::new(&lsp_tab, &tab_file);
        let t = Target {
            text: &tab_file,
            selection: &selection,
            word_start: 7,
            origin: &origin,
            indent_unit: &tab_indent,
            line_ending: "\n",
        };
        let tx = accept(&edit, Some(parsed), &[], Mode::Insert, &t);
        let (result, ranges) = applied(&tab_file, tx);
        assert_eq!(
            result,
            "<div>\n\t<ul>\n\t\t<li></li>\n\t\t<li></li>\n\t\t<li></li>\n\t</ul>\n</div>\n"
        );
        assert_eq!(&result[ranges[0].0..ranges[0].0 + 5], "</li>");

        // Empty or flat file falls back to Tab's default width (4 spaces).
        assert_eq!(detect_indent_unit(&Rope::from_str("ul>li*3"), 4), "    ");
        // Four-space file detects 4 spaces, ignoring 1-space ` *` comment continuations.
        let rust_file = Rope::from_str("/*\n * comment\n */\nfn main() {\n    let x = 1;\n}\n");
        assert_eq!(detect_indent_unit(&rust_file, 4), "    ");
    }

    #[test]
    fn accepting_a_word_typed_in_full_changes_nothing() {
        let text = Rope::from_str("len");
        let origin = Origin::new(text.clone());
        let selection = Selection::point(3);
        let lsp = CompletionItem {
            label: "len".into(),
            ..Default::default()
        };
        let edit = ItemEdit::new(&lsp, &text);
        let tx = accept(
            &edit,
            None,
            &[],
            Mode::Insert,
            &target(&text, &selection, 0, &origin),
        );
        assert!(tx.changes.is_empty());
        assert_eq!(tx.selection, Some(Selection::point(3)));
    }
}
