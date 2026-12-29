//! Blocks: paragraphs, headings, lists, quotes, fences, tables, rules.

use flux_lsp::lsp_types::{MarkupContent, MarkupKind};

use crate::api::{Align, CodeBlock, Table};
use crate::model::markdown::{Block, BlockParser, Open, Span, SpanStyle, parse_inline};

/// Parses Markdown into blocks.
pub fn parse(markdown: &str) -> Vec<Block> {
    parse_at_depth_with(markdown, 0, false)
}

/// Parses Markdown into blocks while preserving single line breaks inside paragraphs, list items,
/// and quotes (for chat messages and inter-agent replies where single newlines are intentional).
pub fn parse_with_breaks(markdown: &str) -> Vec<Block> {
    parse_at_depth_with(markdown, 0, true)
}

pub(in crate::model::markdown) fn parse_at_depth_with(
    markdown: &str,
    depth: usize,
    breaks: bool,
) -> Vec<Block> {
    let mut parser = BlockParser {
        depth,
        breaks,
        ..BlockParser::default()
    };
    let lines: Vec<&str> = markdown.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let trimmed = line.trim_start();
        let indent = indent_width(line);
        if let Some(align) = lines
            .get(i)
            .filter(|_| trimmed.contains('|'))
            .and_then(|next| table_separator(next))
            .filter(|align| align.len() == table_cells(trimmed).len())
        {
            parser.close();
            i += 1;
            let header = table_cells(trimmed);
            let mut rows = Vec::new();
            while let Some(row) = lines.get(i).map(|line| line.trim()) {
                if row.is_empty() || !row.contains('|') {
                    break;
                }
                let mut cells = table_cells(row);
                cells.resize(align.len(), String::new());
                rows.push(cells.iter().map(|cell| parse_inline(cell)).collect());
                i += 1;
            }
            parser.blocks.push(Block::Table(Table {
                header: header.iter().map(|cell| parse_inline(cell)).collect(),
                align,
                rows,
            }));
        } else if let Some((fence, info)) = fence_start(trimmed) {
            parser.close();
            let block = parse_fenced_block(&lines, &mut i, fence, info, indent);
            parser.blocks.push(Block::Code(block));
        } else if trimmed.is_empty() {
            parser.close();
        } else if is_rule(trimmed) {
            parser.close();
            parser.blocks.push(Block::Rule);
        } else if let Some((level, heading)) = heading_level(trimmed) {
            parser.close();
            parser.blocks.push(Block::Heading {
                level,
                spans: parse_inline(heading),
            });
        } else if let Some((marker, rest)) = list_marker(trimmed) {
            parser.close();
            let (marker, checked, rest) = match task_marker(rest) {
                Some((done, body)) => {
                    let lead = if marker == "•" {
                        "-"
                    } else {
                        marker.as_str()
                    };
                    let sign = if done { "x" } else { " " };
                    (format!("{lead} [{sign}]"), Some(done), body)
                }
                None => (marker, None, rest),
            };
            parser.open = Open::Item {
                depth: indent / 2,
                marker,
                checked,
                lines: vec![rest],
            };
        } else if let Some(rest) = trimmed.strip_prefix('>') {
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            match &mut parser.open {
                Open::Quote(lines) => lines.push(rest),
                _ => {
                    parser.close();
                    parser.open = Open::Quote(vec![rest]);
                }
            }
        } else {
            match &mut parser.open {
                Open::Paragraph(lines) | Open::Quote(lines) => lines.push(line),
                Open::Item { lines, .. } => lines.push(trimmed),
                Open::None => parser.open = Open::Paragraph(vec![line]),
            }
        }
    }
    parser.close();
    parser.blocks
}

/// Consumes the body and closing fence of a fenced code block starting at `*index`.
///
/// Supports nested fenced blocks with an info string (such as ` ```zsh ... ``` ` inside a
/// ` ```markdown ` fence) using balanced lookahead: an inner closing fence only decrements nesting
/// when enough unmatched outer closing fences remain later in `lines`, preserving CommonMark
/// termination if an inner fence was left unclosed.
fn parse_fenced_block(
    lines: &[&str],
    index: &mut usize,
    fence: &str,
    info: &str,
    indent: usize,
) -> CodeBlock {
    let mut code = Vec::new();
    let mut nested = 0usize;
    while *index < lines.len() {
        let line = lines[*index];
        *index += 1;
        let trimmed = line.trim_start();
        if is_fence_end(trimmed, fence) {
            if nested > 0 && has_outer_fence_closes(lines, *index, fence, nested) {
                nested -= 1;
                code.push(strip_indent(line, indent));
                continue;
            }
            break;
        }
        if let Some((inner_fence, inner_info)) = fence_start(trimmed)
            && is_same_fence_family(inner_fence, fence)
            && !inner_info.is_empty()
        {
            nested += 1;
        }
        code.push(strip_indent(line, indent));
    }
    let language = info
        .split_whitespace()
        .next()
        .map(|word| word.trim_matches(['{', '}', '.']).to_ascii_lowercase())
        .filter(|word| !word.is_empty());
    CodeBlock {
        language,
        text: code.join("\n"),
        highlights: Vec::new(),
    }
}

/// Whether `inner` uses the same fence character as `outer` and is at least as long (so its
/// matching closing fence would also satisfy `is_fence_end(_, outer)`).
pub(in crate::model::markdown) fn is_same_fence_family(inner: &str, outer: &str) -> bool {
    inner.as_bytes().first() == outer.as_bytes().first() && inner.len() >= outer.len()
}

/// Lookahead over `lines[from..]`: returns `true` if at least `needed` unmatched closing fences
/// for `fence` appear later, accounting for any subsequent balanced `fence<info> ... fence` pairs.
fn has_outer_fence_closes(lines: &[&str], from: usize, fence: &str, needed: usize) -> bool {
    let mut inner_depth = 0usize;
    let mut unmatched_closes = 0usize;
    for line in &lines[from..] {
        let trimmed = line.trim_start();
        if is_fence_end(trimmed, fence) {
            if inner_depth == 0 {
                unmatched_closes += 1;
                if unmatched_closes >= needed {
                    return true;
                }
            } else {
                inner_depth -= 1;
            }
        } else if let Some((inner_fence, inner_info)) = fence_start(trimmed)
            && is_same_fence_family(inner_fence, fence)
            && !inner_info.is_empty()
        {
            inner_depth += 1;
        }
    }
    false
}

/// Documentation as the server marked it up: Markdown or plain text.
pub fn markup(content: &MarkupContent) -> Vec<Block> {
    match content.kind {
        MarkupKind::Markdown => parse(&content.value),
        MarkupKind::PlainText => plain(&content.value),
    }
}

/// Removes empty paragraphs, and rules at the edges or next to each other (a hover put together
/// from parts often has them).
pub fn tidy(blocks: &mut Vec<Block>) {
    blocks.retain(|block| match block {
        Block::Paragraph(spans) => spans.iter().any(|span| !span.text.trim().is_empty()),
        _ => true,
    });
    let mut previous_rule = true;
    blocks.retain(|block| {
        let rule = *block == Block::Rule;
        let keep = !(rule && previous_rule);
        previous_rule = rule;
        keep
    });
    if blocks.last() == Some(&Block::Rule) {
        blocks.pop();
    }
}

/// Plain text (`plaintext` documentation): paragraphs by blank lines, line breaks kept, no markup.
pub fn plain(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut flush = |paragraph: &mut Vec<&str>| {
        if !paragraph.is_empty() {
            blocks.push(Block::Paragraph(vec![Span {
                text: paragraph.join("\n"),
                style: SpanStyle::default(),
                target: None,
            }]));
            paragraph.clear();
        }
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&mut paragraph);
        } else {
            paragraph.push(line.trim_end());
        }
    }
    flush(&mut paragraph);
    blocks
}

/// The lines of a paragraph as one text: a line break becomes a space, except a hard break (two
/// spaces or a backslash at the end of the line), which stays a line break.
pub fn join_lines(lines: &[&str]) -> String {
    let mut text = String::new();
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim_start();
        let last = i + 1 == lines.len();
        if let Some(stripped) = line.strip_suffix('\\').filter(|_| !last) {
            text.push_str(stripped);
            text.push('\n');
        } else if line.ends_with("  ") && !last {
            text.push_str(line.trim_end());
            text.push('\n');
        } else {
            text.push_str(line.trim_end());
            if !last {
                text.push(' ');
            }
        }
    }
    text
}

/// Joins consecutive lines while preserving every explicit newline.
pub(in crate::model::markdown) fn join_lines_preserving_breaks(lines: &[&str]) -> String {
    let mut text = String::new();
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim_start();
        let last = i + 1 == lines.len();
        if let Some(stripped) = line.strip_suffix('\\').filter(|_| !last) {
            text.push_str(stripped);
        } else {
            text.push_str(line.trim_end());
        }
        if !last {
            text.push('\n');
        }
    }
    text
}

/// Leading whitespace width, a tab counting as 4.
pub fn indent_width(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

/// Removes up to `indent` leading spaces (the fence's own indentation) from a code line.
pub fn strip_indent(line: &str, indent: usize) -> &str {
    let spaces = line.bytes().take(indent).take_while(|b| *b == b' ').count();
    &line[spaces..]
}

/// "```rust" → the fence ("```") and the info string ("rust").
pub fn fence_start(line: &str) -> Option<(&str, &str)> {
    let marker = line.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = line.chars().take_while(|c| *c == marker).count();
    if len < 3 {
        return None;
    }
    let (fence, info) = line.split_at(len);
    // A backtick fence's info string can't contain backticks (that is inline code).
    if marker == '`' && info.contains('`') {
        return None;
    }
    Some((fence, info.trim()))
}

pub fn is_fence_end(line: &str, fence: &str) -> bool {
    let marker = fence.chars().next().unwrap_or('`');
    let len = line.chars().take_while(|c| *c == marker).count();
    len >= fence.len() && line[len..].trim().is_empty()
}

/// The cells of a table row: `| a | b |` → ["a", "b"] (the outer pipes are optional, `\|` is a
/// pipe inside a cell).
pub fn table_cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line
        .strip_suffix('|')
        .filter(|_| !line.ends_with("\\|"))
        .unwrap_or(line);
    let mut cells = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cells.last_mut().unwrap().push('|');
                chars.next();
            }
            '|' => cells.push(String::new()),
            c => cells.last_mut().unwrap().push(c),
        }
    }
    cells
        .into_iter()
        .map(|cell| cell.trim().to_string())
        .collect()
}

/// A table's separator row (`|---|:-:|--:|`, one dash is enough): the columns' alignment.
pub fn table_separator(line: &str) -> Option<Vec<Align>> {
    let cells = table_cells(line);
    if cells.is_empty() || !line.contains('-') {
        return None;
    }
    cells
        .iter()
        .map(|cell| {
            let dashes = cell.trim_matches(':');
            if dashes.is_empty() || !dashes.chars().all(|c| c == '-') {
                return None;
            }
            Some(match (cell.starts_with(':'), cell.ends_with(':')) {
                (true, true) => Align::Center,
                (false, true) => Align::Right,
                _ => Align::Left,
            })
        })
        .collect()
}

/// `---`, `***`, `___` (spaces allowed between).
pub fn is_rule(line: &str) -> bool {
    let mut chars = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = chars.next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let mut count = 1;
    for c in chars {
        if c != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

/// An ATX heading (`## Title ##`): its level (1–6) and its text.
pub fn heading_level(line: &str) -> Option<(u8, &str)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &line[level..];
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    Some((level as u8, rest.trim().trim_end_matches('#').trim_end()))
}

/// A task list checkbox at the start of a list item: `[ ] text`, `[x] text`, `[X] text`.
pub fn task_marker(rest: &str) -> Option<(bool, &str)> {
    let checked = match rest.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let after = &rest[3..];
    (after.is_empty() || after.starts_with(' ')).then(|| (checked, after.trim_start()))
}

/// "- item", "* item", "+ item" → ("•", "item"); "1. item", "2) item" → ("1.", "item").
pub fn list_marker(line: &str) -> Option<(String, &str)> {
    if let Some(rest) = line
        .strip_prefix(['-', '*', '+'])
        .and_then(|rest| rest.strip_prefix(' '))
    {
        return Some(("•".to_string(), rest.trim_start()));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 9 {
        return None;
    }
    let rest = line[digits..].strip_prefix(['.', ')'])?.strip_prefix(' ')?;
    Some((format!("{}.", &line[..digits]), rest.trim_start()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::markdown::{fence_language, parse_inline_document};

    fn text(spans: &[Span]) -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    }

    fn span(text: &str, style: SpanStyle) -> Span {
        Span {
            text: text.to_string(),
            style,
            target: None,
        }
    }

    const PLAIN: SpanStyle = SpanStyle {
        code: false,
        bold: false,
        italic: false,
        link: false,
        kbd: false,
        strike: false,
        mark: false,
        color: None,
        hidden: false,
    };

    const CODE: SpanStyle = SpanStyle {
        code: true,
        ..PLAIN
    };

    #[test]
    fn documents_read_inline_html_the_chat_keeps_it_as_text() {
        let source = "Press <kbd>⌘</kbd><kbd>P</kbd>, <b>bold</b>, ~~old~~, <a href=\"https://x.dev\">site</a>, \
                      ![logo](logo.png) and Option<S> or a <b> alone";
        let doc = parse_inline_document(source);
        let keys: Vec<&str> = doc
            .iter()
            .filter(|span| span.style.kbd)
            .map(|span| span.text.as_str())
            .collect();
        assert_eq!(keys, ["⌘", "P"]);
        assert!(
            doc.iter()
                .any(|span| span.text == "bold" && span.style.bold)
        );
        assert!(
            doc.iter()
                .any(|span| span.text == "old" && span.style.strike)
        );
        assert!(doc.iter().any(|span| {
            span.text == "site"
                && span.style.link
                && span.target.as_deref() == Some("https://x.dev")
        }));
        let plain = text(&doc).replace('\u{2009}', "");
        assert!(
            plain.ends_with("site, logo and Option<S> or a <b> alone"),
            "{plain}"
        );
        // The chat's flavor keeps inline HTML as text, while parsing strikethrough.
        let chat = parse_inline(source);
        assert!(chat.iter().all(|span| !span.style.kbd));
        assert!(
            chat.iter()
                .any(|span| span.text == "old" && span.style.strike)
        );
        assert!(text(&chat).contains("<kbd>⌘</kbd>"));
    }

    #[test]
    fn rust_analyzer_hover_splits_into_code_rule_and_prose() {
        let hover = "```rust\nstd::vec\n```\n\n```rust\npub struct Vec<T>\n```\n\n---\n\n\
                     A contiguous growable array type, written as `Vec<T>`.\n\nSee **also** \
                     [`VecDeque`](https://doc.rust-lang.org/std/collections/struct.VecDeque.html).";
        let blocks = parse(hover);
        assert_eq!(blocks.len(), 5, "{blocks:#?}");
        let Block::Code(path) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(path.language.as_deref(), Some("rust"));
        assert_eq!(path.text, "std::vec");
        assert!(matches!(&blocks[1], Block::Code(c) if c.text == "pub struct Vec<T>"));
        assert_eq!(blocks[2], Block::Rule);
        let Block::Paragraph(spans) = &blocks[3] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(
            spans,
            &[
                span("A contiguous growable array type, written as ", PLAIN),
                span("Vec<T>", CODE),
                span(".", PLAIN),
            ]
        );
        let Block::Paragraph(spans) = &blocks[4] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(text(spans), "See also VecDeque.");
        assert!(spans.iter().any(|s| s.text == "also" && s.style.bold));
        assert!(
            spans
                .iter()
                .any(|s| s.text == "VecDeque" && s.style.code && s.style.link)
        );
    }

    #[test]
    fn paragraph_lines_join_and_hard_breaks_stay() {
        let blocks = parse("one\ntwo  \nthree\\\nfour");
        assert_eq!(
            blocks,
            [Block::Paragraph(vec![span("one two\nthree\nfour", PLAIN)])]
        );
    }

    #[test]
    fn lists_headings_and_quotes() {
        let blocks = parse("# Title\n- first\n  continued\n  - nested\n2. second\n> quoted\nlazy");
        assert_eq!(
            blocks[0],
            Block::Heading {
                level: 1,
                spans: vec![span("Title", PLAIN)]
            }
        );
        assert_eq!(
            blocks[1],
            Block::Item {
                depth: 0,
                marker: "•".into(),
                checked: None,
                spans: vec![span("first continued", PLAIN)]
            }
        );
        assert!(matches!(
            &blocks[2],
            Block::Item {
                depth: 1,
                checked: None,
                ..
            }
        ));
        assert!(matches!(&blocks[3], Block::Item { marker, .. } if marker == "2."));
        assert_eq!(blocks[4], Block::Quote(vec![span("quoted lazy", PLAIN)]));
    }

    #[test]
    fn fences_keep_their_content_verbatim() {
        let blocks = parse("~~~~ Python extra\n  x = 1\n```\n# not a heading\n~~~~\nafter");
        let Block::Code(code) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(code.language.as_deref(), Some("python"));
        assert_eq!(code.text, "  x = 1\n```\n# not a heading");
        assert_eq!(blocks[1], Block::Paragraph(vec![span("after", PLAIN)]));
        // An unclosed fence runs to the end; an indented fence loses its indentation.
        let blocks = parse("  ```\n  let a;\n    let b;");
        assert!(matches!(&blocks[0], Block::Code(c) if c.text == "let a;\n  let b;"));
    }

    #[test]
    fn nested_fenced_blocks_inside_markdown_stay_in_one_code_block() {
        let md = concat!(
            "```markdown\n",
            "## Setup\n",
            "\n",
            "Run commands:\n",
            "```zsh\n",
            "cd /tmp\n",
            "export CARGO_BUILD_JOBS=1\n",
            "```\n",
            "\n",
            "And tests:\n",
            "```rust\n",
            "fn main() {}\n",
            "```\n",
            "\n",
            "Done.\n",
            "```\n",
            "\n",
            "After card.",
        );
        let blocks = parse(md);
        assert_eq!(blocks.len(), 2, "{blocks:#?}");
        let Block::Code(code) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(code.language.as_deref(), Some("markdown"));
        assert!(
            code.text
                .contains("```zsh\ncd /tmp\nexport CARGO_BUILD_JOBS=1\n```")
        );
        assert!(code.text.contains("```rust\nfn main() {}\n```"));
        assert!(code.text.ends_with("Done."));
        assert_eq!(
            blocks[1],
            Block::Paragraph(vec![span("After card.", PLAIN)])
        );
    }

    #[test]
    fn unclosed_inner_fence_preserves_commonmark_and_following_blocks() {
        // No outer closing fence after the inner close: must not swallow the rest of the doc.
        let single_close = "```markdown\n```zsh\necho hi\n```\nNormal paragraph.";
        let blocks = parse(single_close);
        assert_eq!(blocks.len(), 2, "{blocks:#?}");
        assert!(matches!(&blocks[0], Block::Code(c) if c.text == "```zsh\necho hi"));
        assert_eq!(
            blocks[1],
            Block::Paragraph(vec![span("Normal paragraph.", PLAIN)])
        );

        // A separate balanced code block later in the document must not be mistaken for the outer
        // close of an unclosed inner fence.
        let with_later_block =
            "```markdown\n```zsh\necho hi\n```\nNormal prose.\n\n```python\nx = 1\n```";
        let blocks = parse(with_later_block);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(matches!(&blocks[0], Block::Code(c) if c.text == "```zsh\necho hi"));
        assert_eq!(
            blocks[1],
            Block::Paragraph(vec![span("Normal prose.", PLAIN)])
        );
        assert!(matches!(
            &blocks[2],
            Block::Code(c) if c.language.as_deref() == Some("python") && c.text == "x = 1"
        ));
    }

    #[test]
    fn four_backtick_and_tilde_fences_handle_nested_blocks() {
        // 4-backtick outer fence naturally contains 3-backtick inner fences (even without info).
        let four = "````markdown\n```\nplain\n```\n```zsh\nls\n```\n````\nTail";
        let blocks = parse(four);
        assert_eq!(blocks.len(), 2, "{blocks:#?}");
        let Block::Code(code) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(code.language.as_deref(), Some("markdown"));
        assert_eq!(code.text, "```\nplain\n```\n```zsh\nls\n```");
        assert_eq!(blocks[1], Block::Paragraph(vec![span("Tail", PLAIN)]));

        // Tilde outer fence containing nested tilde block with info string.
        let tildes = "~~~markdown\n~~~zsh\necho 1\n~~~\nAfter inner\n~~~\nOutside";
        let blocks = parse(tildes);
        assert_eq!(blocks.len(), 2, "{blocks:#?}");
        let Block::Code(code) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(code.language.as_deref(), Some("markdown"));
        assert_eq!(code.text, "~~~zsh\necho 1\n~~~\nAfter inner");
        assert_eq!(blocks[1], Block::Paragraph(vec![span("Outside", PLAIN)]));

        // Two levels of nesting inside backticks.
        let deep = "```markdown\n```md\n```zsh\nid\n```\n```\nEnd\n```";
        let blocks = parse(deep);
        assert_eq!(blocks.len(), 1, "{blocks:#?}");
        let Block::Code(code) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(code.text, "```md\n```zsh\nid\n```\n```\nEnd");
    }

    #[test]
    fn emphasis_needs_matching_delimiters() {
        let spans = parse_inline("a *b* __c__ ***d*** snake_case_name 2 * 3 * 4 *open");
        assert_eq!(text(&spans), "a b c d snake_case_name 2 * 3 * 4 *open");
        let style_of = |t: &str| spans.iter().find(|s| s.text == t).unwrap().style;
        assert!(style_of("b").italic && !style_of("b").bold);
        assert!(style_of("c").bold && !style_of("c").italic);
        assert!(style_of("d").bold && style_of("d").italic);
        assert!(parse_inline("_x_")[0].style.italic);
    }

    #[test]
    fn code_spans_escapes_and_entities() {
        assert_eq!(
            parse_inline("``a ` b`` and ` x `"),
            vec![span("a ` b", CODE), span(" and ", PLAIN), span("x", CODE)]
        );
        assert_eq!(
            text(&parse_inline("\\*not\\* &lt;T&gt; &amp; &#65;")),
            "*not* <T> & A"
        );
        // An unmatched backtick stays text.
        assert_eq!(parse_inline("a `b"), vec![span("a `b", PLAIN)]);
    }

    #[test]
    fn links_show_their_text() {
        let spans = parse_inline("see [the docs](https://x.y/(a)) and <https://x.y> or [ref][1]");
        assert_eq!(text(&spans), "see the docs and https://x.y or ref");
        assert!(spans.iter().filter(|s| s.style.link).count() == 3);
        // Their targets, for a click (part 10.3).
        let targets: Vec<_> = spans.iter().filter_map(|s| s.target.as_deref()).collect();
        assert_eq!(targets, vec!["https://x.y/(a)", "https://x.y"]);
        let spans = parse_inline("[a](https://a.b \"Title\")[b](<https://c.d>)");
        let targets: Vec<_> = spans.iter().map(|s| s.target.as_deref()).collect();
        assert_eq!(targets, vec![Some("https://a.b"), Some("https://c.d")]);
        // Plain brackets are not links; brackets around code are (rustdoc).
        assert_eq!(text(&parse_inline("[1, 2] [`Vec`]")), "[1, 2] Vec");
        assert_eq!(text(&parse_inline("a<br>b <T>")), "a\nb <T>");
    }

    #[test]
    fn tidy_drops_empty_paragraphs_and_stray_rules() {
        let mut blocks = vec![
            Block::Rule,
            Block::Paragraph(vec![span(" ", PLAIN)]),
            Block::Paragraph(vec![span("a", PLAIN)]),
            Block::Rule,
            Block::Rule,
            Block::Paragraph(vec![span("b", PLAIN)]),
            Block::Rule,
        ];
        tidy(&mut blocks);
        assert_eq!(
            blocks,
            [
                Block::Paragraph(vec![span("a", PLAIN)]),
                Block::Rule,
                Block::Paragraph(vec![span("b", PLAIN)]),
            ]
        );
    }

    #[test]
    fn plain_text_keeps_line_breaks() {
        assert_eq!(
            plain("first\nsecond\n\n\nthird *not bold*"),
            [
                Block::Paragraph(vec![span("first\nsecond", PLAIN)]),
                Block::Paragraph(vec![span("third *not bold*", PLAIN)]),
            ]
        );
    }

    #[test]
    fn rules_and_list_markers() {
        assert!(is_rule("---") && is_rule("* * *") && is_rule("___"));
        assert!(!is_rule("--") && !is_rule("-*-") && !is_rule("--- x"));
        assert_eq!(list_marker("10) x"), Some(("10.".into(), "x")));
        assert_eq!(list_marker("-x"), None);
        assert_eq!(list_marker("1.5 x"), None);
    }

    #[test]
    fn fence_languages_resolve_by_name_extension_and_alias() {
        flux_syntax::standard::register();
        let name = |info: &str| fence_language(info).map(|l| l.name().to_string());
        assert_eq!(name("rust").as_deref(), Some("rust"));
        assert_eq!(name("rs").as_deref(), Some("rust"));
        assert_eq!(name("py").as_deref(), Some("python"));
        assert_eq!(name("golang").as_deref(), Some("go"));
        assert_eq!(name("sh").as_deref(), Some("bash"));
        assert_eq!(name("text"), None);
    }

    #[test]
    fn tables_with_alignment_and_ragged_rows() {
        let blocks = parse(
            "Intro\n| Name | Count | Note |\n|:-----|------:|:----:|\n| a | 1 | x \\| y |\n| b |\n\nAfter",
        );
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        let Block::Table(table) = &blocks[1] else {
            panic!("{blocks:#?}");
        };
        assert_eq!(table.align, [Align::Left, Align::Right, Align::Center]);
        assert_eq!(text(&table.header[1]), "Count");
        assert_eq!(table.rows.len(), 2);
        assert_eq!(text(&table.rows[0][2]), "x | y");
        // A short row gets empty cells.
        assert_eq!(table.rows[1].len(), 3);
        // Models write short separators too.
        let blocks = parse("| a | b | c |\n|:--|-:|:-:|\n| 1 | 2 | 3 |");
        assert!(
            matches!(&blocks[..], [Block::Table(table)]
                if table.align == [Align::Left, Align::Right, Align::Center]),
            "{blocks:#?}"
        );
        // Nor is a list under a line with a pipe one, or a row of pipes and colons.
        for prose in ["a | b\n- c", "a | b\n:|:"] {
            assert!(!matches!(&parse(prose)[0], Block::Table(_)), "{prose}");
        }
        // A pipe in prose without a separator row is not a table.
        assert!(matches!(&parse("a | b\nc")[0], Block::Paragraph(_)));
    }

    #[test]
    fn headings_preserve_levels_and_inline_markup() {
        let blocks = parse("# One\n## :blue[Two]\n### ==Three==\n#### Four");
        let levels: Vec<(u8, String)> = blocks
            .iter()
            .map(|b| match b {
                Block::Heading { level, spans } => (*level, text(spans)),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            levels,
            [
                (1, "One".into()),
                (2, "Two".into()),
                (3, "Three".into()),
                (4, "Four".into()),
            ]
        );
    }

    #[test]
    fn task_items_parse_checked_state_and_preserve_regular_lists() {
        let blocks = parse(
            "- [x] done\n- [X] also done\n- [ ] left\n  - [x] nested\n- [?] not task\n- [x]glued",
        );
        assert!(
            matches!(&blocks[0], Block::Item { checked: Some(true), marker, spans, .. } if marker == "- [x]" && text(spans) == "done")
        );
        assert!(
            matches!(&blocks[1], Block::Item { checked: Some(true), spans, .. } if text(spans) == "also done")
        );
        assert!(
            matches!(&blocks[2], Block::Item { checked: Some(false), marker, spans, .. } if marker == "- [ ]" && text(spans) == "left")
        );
        assert!(matches!(
            &blocks[3],
            Block::Item {
                depth: 1,
                checked: Some(true),
                ..
            }
        ));
        assert!(
            matches!(&blocks[4], Block::Item { checked: None, spans, .. } if text(spans) == "[?] not task")
        );
        assert!(
            matches!(&blocks[5], Block::Item { checked: None, spans, .. } if text(spans) == "[x]glued")
        );
    }

    #[test]
    fn a_numbered_task_keeps_its_number() {
        let blocks = parse("1. [x] done\n2. [ ] left");
        assert!(
            matches!(&blocks[0], Block::Item { checked: Some(true), marker, .. } if marker == "1. [x]")
        );
        assert!(
            matches!(&blocks[1], Block::Item { checked: Some(false), marker, .. } if marker == "2. [ ]")
        );
    }

    #[test]
    fn callouts_parse_all_five_kinds_nested_blocks_and_keep_quotes() {
        use crate::model::markdown::CalloutKind;
        let md = concat!(
            "> [!note] Выноски\n",
            "> Пять видов.\n",
            ">\n",
            "> - [x] задача\n",
            "\n",
            "> [!TIP]\n",
            "> Без заголовка.\n",
            "\n",
            "> [!important] Важно\n",
            "> ```rust\n",
            "> let x = 1;\n",
            "> ```\n",
            "\n",
            "> [!warning] Внимание\n",
            "> [!caution] Не заголовок внутри.\n",
            "\n",
            "> [!caution] Осторожно\n",
            "> Текст.\n",
            "\n",
            "> [!unknown] Обычная цитата\n",
        );
        let blocks = parse(md);
        assert_eq!(blocks.len(), 6, "{blocks:#?}");
        assert!(matches!(
            &blocks[0],
            Block::Callout { kind: CalloutKind::Note, title, blocks }
            if text(title) == "Выноски" && blocks.len() == 2
        ));
        assert!(matches!(
            &blocks[1],
            Block::Callout { kind: CalloutKind::Tip, title, blocks }
            if title.is_empty() && blocks.len() == 1
        ));
        assert!(matches!(
            &blocks[2],
            Block::Callout { kind: CalloutKind::Important, blocks, .. }
            if matches!(blocks.as_slice(), [Block::Code(c)] if c.language.as_deref() == Some("rust"))
        ));
        assert!(matches!(
            &blocks[3],
            Block::Callout {
                kind: CalloutKind::Warning,
                ..
            }
        ));
        assert!(matches!(
            &blocks[4],
            Block::Callout {
                kind: CalloutKind::Caution,
                ..
            }
        ));
        assert!(matches!(&blocks[5], Block::Quote(_)));
        assert!(crate::model::markdown::has_code(&blocks));
    }

    #[test]
    fn colors_marker_strikethrough_and_code_immutability() {
        use crate::model::markdown::TextColor;
        let spans = parse_inline(
            ":green[ok] :red[bad] :orange[warn] :blue[info] :violet[note] :gray[dim] \
             ==mark== ~~old~~ :yellow[raw] :Green[raw] :green[] :green[unclosed \
             std::green[0] foo:red[0] a == b == c === ~~ a ~~ `:green[code]` `==code==` `~~code~~`",
        );
        let has_color = |word: &str, role: TextColor| {
            spans
                .iter()
                .any(|s| s.text == word && s.style.color == Some(role))
        };
        assert!(has_color("ok", TextColor::Green));
        assert!(has_color("bad", TextColor::Red));
        assert!(has_color("warn", TextColor::Orange));
        assert!(has_color("info", TextColor::Blue));
        assert!(has_color("note", TextColor::Violet));
        assert!(has_color("dim", TextColor::Gray));
        assert!(spans.iter().any(|s| s.text == "mark" && s.style.mark));
        assert!(spans.iter().any(|s| s.text == "old" && s.style.strike));
        // Invalid/ambiguous/unclosed/code patterns stay untouched.
        let full = text(&spans);
        for kept in [
            ":yellow[raw]",
            ":Green[raw]",
            ":green[]",
            ":green[unclosed",
            "std::green[0]",
            "foo:red[0]",
            "a == b == c ===",
            "~~ a ~~",
        ] {
            assert!(full.contains(kept), "missing {kept:?} in {full:?}");
        }
        for code in [":green[code]", "==code==", "~~code~~"] {
            assert!(
                spans.iter().any(|s| s.text == code
                    && s.style.code
                    && s.style.color.is_none()
                    && !s.style.mark
                    && !s.style.strike),
                "code altered: {code:?} in {spans:#?}"
            );
        }
        // Fenced code blocks never parse new markup.
        let fenced = parse("```rust\nlet a = \":green[x] ==y== ~~z~~\";\n// > [!note] - [x]\n```");
        assert!(matches!(
            fenced.as_slice(),
            [Block::Code(c)] if c.text == "let a = \":green[x] ==y== ~~z~~\";\n// > [!note] - [x]"
        ));
    }
}
