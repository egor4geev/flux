use flux_core::text::{line_end, line_len, line_start};
use flux_core::{Assoc, ChangeSet, Range, Rope, Selection, Transaction};
use flux_syntax::Syntax;

use crate::model::comment::implementations::jsx::is_jsx_markup_line;
use crate::model::comment::{CommentSyntax, comment_syntax};

/// Toggles line comments (`⌘/`) across all lines touched by `selection`.
///
/// - Line-comment languages (`//`, `#`, `--`): inserts or removes the prefix at the minimum
///   leading indentation of the non-blank lines.
/// - Block-only languages (CSS `/* … */`, HTML/Markdown/Vue/Svelte/Astro/Angular `<!-- … -->`):
///   wraps or unwraps each non-blank line individually around its trimmed content, skipping lines
///   that already contain the closing delimiter.
/// - JSX/TSX: uses `{/* … */}` on lines inside JSX markup children (outside `{…}` expressions and
///   attribute lists), and `//` on regular JS/TS code.
/// - Empty cursors advance to the next line in the same column (clamped to its end), staying put
///   on the last line; non-empty selections are preserved.
pub fn toggle_line_comment(
    text: &Rope,
    selection: &Selection,
    language: Option<&str>,
    syntax: Option<&Syntax>,
) -> Option<Transaction> {
    let comment = comment_syntax(language);
    if matches!(language, Some("jsx" | "tsx" | "javascript")) {
        return toggle_jsx_or_js_lines(text, selection, language, syntax);
    }
    let lines = affected_lines(text, selection);
    if lines.is_empty() {
        return None;
    }
    let changes = if let Some(prefix) = comment.line {
        collect_line_prefix_changes(text, &lines, prefix)
    } else if let Some((open, close)) = comment.block {
        collect_block_line_changes(text, &lines, open, close)
    } else {
        return None;
    };
    build_line_comment_tx(text, selection, changes)
}

/// Toggles block comments (`⌥⌘/`) around each selection, or unwraps an enclosing block comment
/// when the caret sits inside one; on an empty caret outside any block comment, inserts `/*  */`
/// (or `<!--  -->`) with the caret in the middle.
pub fn toggle_block_comment(
    text: &Rope,
    selection: &Selection,
    syntax: CommentSyntax,
) -> Option<Transaction> {
    let (open, close) = syntax.block?;
    let mut changes: Vec<(usize, usize, Option<String>)> = Vec::new();
    let mut ranges: Vec<Range> = Vec::with_capacity(selection.len());
    let mut delta: isize = 0;

    for range in selection.iter() {
        if let Some((del_start, del_end, inner)) = block_uncomment_target(text, range, open, close)
        {
            let new_len = inner.chars().count();
            let shifted_start = (del_start as isize + delta).max(0) as usize;
            ranges.push(if range.is_empty() {
                Range::point(shifted_start)
            } else {
                Range::new(shifted_start, shifted_start + new_len)
            });
            delta += new_len as isize - (del_end - del_start) as isize;
            changes.push((del_start, del_end, Some(inner)));
        } else if range.is_empty() {
            let insert = format!("{open}  {close}");
            let new_len = insert.chars().count();
            let caret = (range.head as isize + delta).max(0) as usize + open.chars().count() + 1;
            ranges.push(Range::point(caret));
            delta += new_len as isize;
            changes.push((range.head, range.head, Some(insert)));
        } else {
            let selected = text.slice(range.from()..range.to()).to_string();
            let wrapped = format!("{open}{selected}{close}");
            let new_len = wrapped.chars().count();
            let shifted_start = (range.from() as isize + delta).max(0) as usize;
            ranges.push(Range::new(shifted_start, shifted_start + new_len));
            delta += new_len as isize - (range.to() - range.from()) as isize;
            changes.push((range.from(), range.to(), Some(wrapped)));
        }
    }
    if changes.is_empty() {
        return None;
    }
    let change_set = ChangeSet::from_changes(text.len_chars(), changes);
    Some(
        Transaction::new(change_set)
            .with_selection(Selection::new(ranges, selection.primary_index())),
    )
}

fn toggle_jsx_or_js_lines(
    text: &Rope,
    selection: &Selection,
    language: Option<&str>,
    syntax: Option<&Syntax>,
) -> Option<Transaction> {
    let mut jsx_lines: Vec<usize> = Vec::new();
    let mut js_lines: Vec<usize> = Vec::new();
    for range in selection.iter() {
        let range_lines = lines_for_range(text, *range);
        let non_blank: Vec<usize> = range_lines
            .iter()
            .copied()
            .filter(|&line| !line_is_blank(text, line))
            .collect();
        let in_jsx = !non_blank.is_empty()
            && non_blank
                .iter()
                .all(|&line| is_jsx_markup_line(text, line, language, syntax));
        if in_jsx {
            jsx_lines.extend(non_blank);
        } else {
            js_lines.extend(range_lines);
        }
    }
    js_lines.sort_unstable();
    js_lines.dedup();
    jsx_lines.sort_unstable();
    jsx_lines.dedup();
    // If the same line was claimed by a JS selection too, let `//` win so edits never overlap.
    jsx_lines.retain(|line| !js_lines.contains(line));

    let mut changes = Vec::new();
    if !js_lines.is_empty() {
        changes.extend(collect_line_prefix_changes(text, &js_lines, "//"));
    }
    if !jsx_lines.is_empty() {
        changes.extend(collect_block_line_changes(text, &jsx_lines, "{/*", "*/}"));
    }
    changes.sort_by_key(|(start, _, _)| *start);
    build_line_comment_tx(text, selection, changes)
}

fn collect_line_prefix_changes(
    text: &Rope,
    lines: &[usize],
    prefix: &str,
) -> Vec<(usize, usize, Option<String>)> {
    let non_blank: Vec<usize> = lines
        .iter()
        .copied()
        .filter(|&line| !line_is_blank(text, line))
        .collect();
    let targets = if non_blank.is_empty() {
        lines
    } else {
        &non_blank
    };
    let all_commented = targets
        .iter()
        .all(|&line| line_comment_start(text, line, prefix).is_some());

    let mut changes = Vec::new();
    if all_commented {
        for &line in targets {
            if let Some((start, len)) = line_comment_start(text, line, prefix) {
                changes.push((start, start + len, None));
            }
        }
    } else {
        let indent_col = targets
            .iter()
            .map(|&line| leading_ws_chars(text, line))
            .min()
            .unwrap_or(0);
        let insert = format!("{prefix} ");
        for &line in targets {
            let at = line_start(text, line)
                + indent_col.min(line_end(text, line) - line_start(text, line));
            changes.push((at, at, Some(insert.clone())));
        }
    }
    changes
}

fn collect_block_line_changes(
    text: &Rope,
    lines: &[usize],
    open: &str,
    close: &str,
) -> Vec<(usize, usize, Option<String>)> {
    let targets: Vec<usize> = lines
        .iter()
        .copied()
        .filter(|&line| !line_is_blank(text, line))
        .collect();
    if targets.is_empty() {
        return Vec::new();
    }
    let all_commented = targets.iter().all(|&line| {
        let (_, _, content) = trimmed_line_span(text, line);
        line_block_comment_inner(&content, open, close).is_some()
    });

    let mut changes = Vec::new();
    for line in targets {
        let (content_start, content_end, content) = trimmed_line_span(text, line);
        if all_commented {
            if let Some(inner) = line_block_comment_inner(&content, open, close) {
                changes.push((content_start, content_end, Some(inner)));
            }
        } else if !content.contains(close) {
            changes.push((
                content_start,
                content_end,
                Some(format!("{open} {content} {close}")),
            ));
        }
    }
    changes
}

fn build_line_comment_tx(
    text: &Rope,
    selection: &Selection,
    changes: Vec<(usize, usize, Option<String>)>,
) -> Option<Transaction> {
    if changes.is_empty() {
        return None;
    }
    let change_set = ChangeSet::from_changes(text.len_chars(), changes);
    let mut after = text.clone();
    change_set.apply(&mut after);
    let last_line = after.len_lines().saturating_sub(1);

    let mapped = selection.transform(|range| {
        if range.is_empty() {
            let line = text.char_to_line(range.head);
            if line < last_line {
                let col = range.head - line_start(text, line);
                let next = line + 1;
                let pos = line_start(&after, next) + col.min(line_len(&after, next));
                Range::point(pos)
            } else {
                Range::point(change_set.map_pos(range.head, Assoc::After))
            }
        } else {
            let anchor = change_set.map_pos(range.anchor, Assoc::After);
            let head = change_set.map_pos(range.head, Assoc::After);
            Range::new(anchor, head)
        }
    });
    Some(Transaction::new(change_set).with_selection(mapped))
}

fn trimmed_line_span(text: &Rope, line: usize) -> (usize, usize, String) {
    let start = line_start(text, line);
    let end = line_end(text, line);
    let ws = leading_ws_chars(text, line);
    let content_start = start + ws;
    let raw = text.slice(content_start..end).to_string();
    let trimmed = raw.trim_end_matches([' ', '\t']);
    let content_end = content_start + trimmed.chars().count();
    (content_start, content_end, trimmed.to_string())
}

fn line_block_comment_inner(content: &str, open: &str, close: &str) -> Option<String> {
    let inner = content.strip_prefix(open)?.strip_suffix(close)?;
    if inner.contains(close) {
        return None;
    }
    let inner = inner.strip_prefix(' ').unwrap_or(inner);
    let inner = inner.strip_suffix(' ').unwrap_or(inner);
    Some(inner.to_string())
}

fn lines_for_range(text: &Rope, range: Range) -> Vec<usize> {
    let first = text.char_to_line(range.from());
    let mut last = text.char_to_line(range.to());
    if last > first && range.to() == line_start(text, last) {
        last -= 1;
    }
    (first..=last).collect()
}

/// Unique ascending line indices touched by `selection` (a selection ending at column 0 of a line
/// does not include that trailing line).
fn affected_lines(text: &Rope, selection: &Selection) -> Vec<usize> {
    let mut lines: Vec<usize> = Vec::new();
    for range in selection.iter() {
        lines.extend(lines_for_range(text, *range));
    }
    lines.sort_unstable();
    lines.dedup();
    lines
}

fn line_is_blank(text: &Rope, line: usize) -> bool {
    let start = line_start(text, line);
    let end = line_end(text, line);
    text.slice(start..end)
        .chars()
        .all(|c| c == ' ' || c == '\t')
}

fn leading_ws_chars(text: &Rope, line: usize) -> usize {
    let start = line_start(text, line);
    let end = line_end(text, line);
    text.slice(start..end)
        .chars()
        .take_while(|&c| c == ' ' || c == '\t')
        .count()
}

/// If `line` starts with `prefix` after leading whitespace, returns `(char_pos, chars_to_remove)`
/// including one optional trailing space after `prefix`.
fn line_comment_start(text: &Rope, line: usize, prefix: &str) -> Option<(usize, usize)> {
    let start = line_start(text, line);
    let end = line_end(text, line);
    let ws = leading_ws_chars(text, line);
    let rest = text.slice(start + ws..end).to_string();
    let after = rest.strip_prefix(prefix)?;
    let extra_space = usize::from(after.starts_with(' '));
    Some((start + ws, prefix.chars().count() + extra_space))
}

/// Checks if `range` selects a block comment or (when empty) sits inside one; returns the char
/// span to replace and the uncommented inner text.
fn block_uncomment_target(
    text: &Rope,
    range: &Range,
    open: &str,
    close: &str,
) -> Option<(usize, usize, String)> {
    let open_len = open.chars().count();
    let close_len = close.chars().count();
    if !range.is_empty() {
        let selected = text.slice(range.from()..range.to()).to_string();
        let trimmed = selected.trim();
        if trimmed.len() >= open.len() + close.len()
            && trimmed.starts_with(open)
            && trimmed.ends_with(close)
        {
            let inner = &trimmed[open.len()..trimmed.len() - close.len()];
            let lead_ws = selected.len() - selected.trim_start().len();
            let trail_ws = selected.len() - selected.trim_end().len();
            let lead_chars = selected[..lead_ws].chars().count();
            let trail_chars = selected[selected.len() - trail_ws..].chars().count();
            return Some((
                range.from() + lead_chars,
                range.to() - trail_chars,
                inner.to_string(),
            ));
        }
        return None;
    }
    let head = range.head;
    let window_start = head.saturating_sub(4096);
    let window_end = (head + 4096).min(text.len_chars());
    let before = text.slice(window_start..head).to_string();
    let open_byte = before.rfind(open)?;
    if before[open_byte + open.len()..].contains(close) {
        return None;
    }
    let after = text.slice(head..window_end).to_string();
    let close_byte = after.find(close)?;
    if after[..close_byte].contains(open) {
        return None;
    }
    let start_char = window_start + before[..open_byte].chars().count();
    let end_char = head + after[..close_byte].chars().count() + close_len;
    let inner_start = start_char + open_len;
    let inner_end = end_char - close_len;
    let mut inner = text.slice(inner_start..inner_end).to_string();
    if inner == "  " {
        inner.clear();
    } else if inner.starts_with(' ') && inner.ends_with(' ') && inner.len() >= 2 {
        inner = inner[1..inner.len() - 1].to_string();
    }
    Some((start_char, end_char, inner))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        src: &str,
        sel: Selection,
        f: impl Fn(&Rope, &Selection) -> Option<Transaction>,
    ) -> (String, Selection) {
        let mut rope = Rope::from_str(src);
        let tx = f(&rope, &sel).expect("expected transaction");
        tx.changes.apply(&mut rope);
        (rope.to_string(), tx.selection.unwrap())
    }

    fn parse_syntax(lang_name: &str, text: &Rope) -> Syntax {
        flux_syntax::standard::register();
        let lang = flux_syntax::language_by_name(lang_name).expect("standard language");
        let mut syntax = Syntax::new(lang);
        if let Some(job) = syntax.parse_job(text) {
            syntax.finish(job.run());
        }
        syntax
    }

    #[test]
    fn line_comment_advances_empty_cursors_and_keeps_selections() {
        // Multi-line: advances to next line at same col (clamped to shorter line); last line stays.
        let src = "int alpha = 1;\nint b;\nint last = 3;";
        let (out, sel) = run(src, Selection::point(10), |t, s| {
            toggle_line_comment(t, s, Some("cpp"), None)
        });
        assert_eq!(out, "// int alpha = 1;\nint b;\nint last = 3;");
        // Line 1 is "int b;" (len 6), col 10 clamps to end of line 1 (18 + 6 = 24).
        assert_eq!(sel.primary(), Range::point(24));

        // Uncommenting line 0 also advances to line 1.
        let (un, sel) = run(&out, Selection::point(4), |t, s| {
            toggle_line_comment(t, s, Some("cpp"), None)
        });
        assert_eq!(un, src);
        assert_eq!(sel.primary(), Range::point(15 + 4));

        // Last line stays on the last line and toggles back cleanly.
        let (out, sel) = run("int x = 1;", Selection::point(4), |t, s| {
            toggle_line_comment(t, s, Some("c"), None)
        });
        assert_eq!(out, "// int x = 1;");
        assert_eq!(sel.primary(), Range::point(7));
        let (back, sel) = run(&out, sel, |t, s| toggle_line_comment(t, s, Some("c"), None));
        assert_eq!(back, "int x = 1;");
        assert_eq!(sel.primary(), Range::point(4));

        // Multiple empty cursors each advance to their own next line.
        let multi = "a = 1;\nb = 2;\nc = 3;\nd = 4;";
        let (out, sel) = run(
            multi,
            Selection::new(vec![Range::point(2), Range::point(16)], 0),
            |t, s| toggle_line_comment(t, s, Some("cpp"), None),
        );
        assert_eq!(out, "// a = 1;\nb = 2;\n// c = 3;\nd = 4;");
        let rope = Rope::from_str(&out);
        assert_eq!(
            sel.ranges(),
            &[
                Range::point(line_start(&rope, 1) + 2),
                Range::point(line_start(&rope, 3) + 2),
            ]
        );

        // Selection is preserved (and toggles back in place).
        let indented = "    if (ok) {\n        run();\n\n    }\n";
        let (out, sel) = run(indented, Selection::single(0, indented.len()), |t, s| {
            toggle_line_comment(t, s, Some("cpp"), None)
        });
        assert_eq!(out, "    // if (ok) {\n    //     run();\n\n    // }\n");
        assert!(!sel.primary().is_empty());
        let (back, _) = run(&out, sel, |t, s| {
            toggle_line_comment(t, s, Some("cpp"), None)
        });
        assert_eq!(back, indented);
    }

    #[test]
    fn block_only_languages_wrap_non_blank_lines_and_skip_closing_delimiters() {
        for (lang, input, commented) in [
            (
                "html",
                "  <div>\n  <span>",
                "  <!-- <div> -->\n  <!-- <span> -->",
            ),
            (
                "css",
                "  color: red;\n  gap: 8px;",
                "  /* color: red; */\n  /* gap: 8px; */",
            ),
            ("markdown", "Hello world", "<!-- Hello world -->"),
            ("vue", "  <p>hi</p>", "  <!-- <p>hi</p> -->"),
            ("svelte", "  <p>hi</p>", "  <!-- <p>hi</p> -->"),
            ("astro", "  <p>hi</p>", "  <!-- <p>hi</p> -->"),
            ("angular", "  <p>hi</p>", "  <!-- <p>hi</p> -->"),
        ] {
            let (out, sel) = run(input, Selection::single(0, input.len()), |t, s| {
                toggle_line_comment(t, s, Some(lang), None)
            });
            assert_eq!(out, commented, "{lang}");
            let (back, _) = run(&out, sel, |t, s| {
                toggle_line_comment(t, s, Some(lang), None)
            });
            assert_eq!(back, input, "{lang}");
        }

        // Single line without selection wraps that line and advances cursor; blank line is a no-op.
        let (out, sel) = run("  <div>\n  <p>", Selection::point(4), |t, s| {
            toggle_line_comment(t, s, Some("html"), None)
        });
        assert_eq!(out, "  <!-- <div> -->\n  <p>");
        let rope = Rope::from_str(&out);
        assert_eq!(sel.primary(), Range::point(line_start(&rope, 1) + 4));
        assert!(
            toggle_line_comment(
                &Rope::from_str("   "),
                &Selection::point(1),
                Some("html"),
                None
            )
            .is_none()
        );

        // A line already containing the closing delimiter is left untouched.
        let has_close = Rope::from_str("  <div><!-- note --></div>");
        assert!(
            toggle_line_comment(&has_close, &Selection::point(2), Some("html"), None).is_none()
        );
        let css_close = Rope::from_str("  color: red; /* ok */");
        assert!(toggle_line_comment(&css_close, &Selection::point(2), Some("css"), None).is_none());
    }

    #[test]
    fn jsx_and_tsx_use_jsx_comments_in_markup_and_slashes_in_code_and_attrs() {
        let src = concat!(
            "function App() {\n",
            "  const x = 1;\n",
            "  return (\n",
            "    <div\n",
            "      className=\"box\"\n",
            "      onClick={() => {\n",
            "        const y = 2;\n",
            "      }}\n",
            "    >\n",
            "      <h1>Hello</h1>\n",
            "      <p>World</p>\n",
            "    </div>\n",
            "  );\n",
            "}\n",
        );
        let rope = Rope::from_str(src);
        let syntax = parse_syntax("tsx", &rope);

        // Plain TS code (`const x = 1;`, line 1) -> `//`.
        let (out, _) = run(src, Selection::point(line_start(&rope, 1) + 2), |t, s| {
            toggle_line_comment(t, s, Some("tsx"), Some(&syntax))
        });
        assert!(out.contains("  // const x = 1;"), "{out}");

        // Attribute line (`className="box"`, line 4) -> `//`.
        let (out, _) = run(src, Selection::point(line_start(&rope, 4) + 6), |t, s| {
            toggle_line_comment(t, s, Some("tsx"), Some(&syntax))
        });
        assert!(out.contains("      // className=\"box\""), "{out}");

        // Code inside `{…}` expression (`const y = 2;`, line 6) -> `//`.
        let (out, _) = run(src, Selection::point(line_start(&rope, 6) + 8), |t, s| {
            toggle_line_comment(t, s, Some("tsx"), Some(&syntax))
        });
        assert!(out.contains("        // const y = 2;"), "{out}");

        // JSX child markup (`<h1>Hello</h1>`, line 9) -> `{/* … */}` and toggles back!
        let line9 = line_start(&rope, 9) + 6;
        let (commented, _) = run(src, Selection::point(line9), |t, s| {
            toggle_line_comment(t, s, Some("tsx"), Some(&syntax))
        });
        assert!(
            commented.contains("      {/* <h1>Hello</h1> */}"),
            "{commented}"
        );
        let rope2 = Rope::from_str(&commented);
        let syntax2 = parse_syntax("tsx", &rope2);
        let (uncommented, _) = run(
            &commented,
            Selection::point(line_start(&rope2, 9) + 6),
            |t, s| toggle_line_comment(t, s, Some("tsx"), Some(&syntax2)),
        );
        assert_eq!(uncommented, src);

        // Multi-line selection inside JSX children wraps every line with `{/* … */}`;
        // selection starting on JS code (`return (`) uses `//` for all lines.
        let sel_children = Selection::single(line_start(&rope, 9), line_end(&rope, 10));
        let (both, _) = run(src, sel_children, |t, s| {
            toggle_line_comment(t, s, Some("tsx"), Some(&syntax))
        });
        assert!(both.contains("      {/* <h1>Hello</h1> */}\n      {/* <p>World</p> */}"));
        let sel_mixed = Selection::single(line_start(&rope, 2), line_end(&rope, 9));
        let (js_all, _) = run(src, sel_mixed, |t, s| {
            toggle_line_comment(t, s, Some("tsx"), Some(&syntax))
        });
        assert!(js_all.contains("  // return ("));
        assert!(!js_all.contains("{/*"));

        // JSX (`jsx` / `javascript`) works identically.
        let js_syntax = parse_syntax("jsx", &rope);
        let (jsx_out, _) = run(src, Selection::point(line9), |t, s| {
            toggle_line_comment(t, s, Some("jsx"), Some(&js_syntax))
        });
        assert!(
            jsx_out.contains("      {/* <h1>Hello</h1> */}"),
            "{jsx_out}"
        );
    }

    #[test]
    fn block_comment_wraps_unwraps_selection_and_enclosing_caret() {
        let syn = comment_syntax(Some("cpp"));
        let (out, sel) = run("int x = 1 + 2;", Selection::single(8, 13), |t, s| {
            toggle_block_comment(t, s, syn)
        });
        assert_eq!(out, "int x = /*1 + 2*/;");
        let (back, _) = run(&out, sel, |t, s| toggle_block_comment(t, s, syn));
        assert_eq!(back, "int x = 1 + 2;");

        let (unwrapped, _) = run("/* hello */", Selection::point(5), |t, s| {
            toggle_block_comment(t, s, syn)
        });
        assert_eq!(unwrapped, "hello");

        let (inserted, sel) = run("int x;", Selection::point(0), |t, s| {
            toggle_block_comment(t, s, syn)
        });
        assert_eq!(inserted, "/*  */int x;");
        assert_eq!(sel.primary(), Range::point(3));
        let (removed, _) = run(&inserted, sel, |t, s| toggle_block_comment(t, s, syn));
        assert_eq!(removed, "int x;");

        // HTML empty block comment still works on ⌥⌘/.
        let (html_empty, sel) = run("", Selection::point(0), |t, s| {
            toggle_block_comment(t, s, comment_syntax(Some("html")))
        });
        assert_eq!(html_empty, "<!--  -->");
        assert_eq!(sel.primary(), Range::point(5));
        assert!(
            toggle_line_comment(&Rope::from_str("hello"), &Selection::point(0), None, None)
                .is_none()
        );
    }
}
