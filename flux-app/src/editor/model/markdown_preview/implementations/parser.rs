use std::ops::Range;

use crate::base::markdown::{self, CodeBlock, Table};
use crate::editor::model::markdown_preview::{
    AlertKind, DocBlock, Kind, Marker, Open, Parser, images_only, inline, parse_lines,
    setext_level, starts_block, strip_tags, task,
};

impl<'a> Parser<'a> {
    pub(in crate::editor::model::markdown_preview) fn run(&mut self) {
        let mut i = 0;
        while i < self.lines.len() {
            i = self.line(i);
        }
        self.close(self.lines.len());
    }

    fn centered(&self) -> bool {
        self.regions.iter().any(|(_, centered)| *centered)
    }

    fn push(&mut self, lines: Range<usize>, kind: Kind) {
        let centered = self.centered();
        self.blocks.push(DocBlock {
            lines: self.offset + lines.start..self.offset + lines.end,
            centered,
            kind,
        });
    }

    /// Handles line `i`; returns the next line to look at.
    fn line(&mut self, i: usize) -> usize {
        let line = self.lines[i];
        let trimmed = line.trim_start();
        let indent = markdown::indent_width(line);

        // A quote goes on while its lines start with `>`, and lazily over a line of text.
        if let Open::Quote { lines, .. } = &mut self.open {
            if let Some(rest) = trimmed.strip_prefix('>') {
                lines.push(rest.strip_prefix(' ').unwrap_or(rest));
                return i + 1;
            }
            if !trimmed.is_empty() && !starts_block(trimmed) {
                lines.push(line);
                return i + 1;
            }
            self.close(i);
        }

        if trimmed.starts_with("<!--") {
            self.close(i);
            let end = (i..self.lines.len())
                .find(|&j| self.lines[j].contains("-->"))
                .unwrap_or(self.lines.len() - 1);
            return end + 1;
        }

        if let Some((fence, info)) = markdown::fence_start(trimmed) {
            self.close(i);
            let mut code = Vec::new();
            let mut end = i + 1;
            while end < self.lines.len() {
                let candidate = self.lines[end];
                if markdown::is_fence_end(candidate.trim_start(), fence) {
                    break;
                }
                code.push(markdown::strip_indent(candidate, indent));
                end += 1;
            }
            let language = info
                .split_whitespace()
                .next()
                .map(|word| word.trim_matches(['{', '}', '.']).to_ascii_lowercase())
                .filter(|word| !word.is_empty());
            let last = end.min(self.lines.len() - 1);
            self.push(
                i..last + 1,
                Kind::Code(CodeBlock {
                    language,
                    text: code.join("\n"),
                    highlights: Vec::new(),
                }),
            );
            self.list_indents.clear();
            return last + 1;
        }

        if trimmed.contains('|')
            && let Some(align) = self
                .lines
                .get(i + 1)
                .and_then(|next| markdown::table_separator(next))
                .filter(|align| align.len() == markdown::table_cells(trimmed).len())
        {
            self.close(i);
            let header = markdown::table_cells(trimmed);
            let mut rows = Vec::new();
            let mut end = i + 2;
            while let Some(row) = self.lines.get(end).map(|line| line.trim()) {
                if row.is_empty() || !row.contains('|') {
                    break;
                }
                let mut cells = markdown::table_cells(row);
                cells.resize(align.len(), String::new());
                rows.push(cells.iter().map(|cell| inline(cell)).collect());
                end += 1;
            }
            self.push(
                i..end,
                Kind::Table(Table {
                    header: header.iter().map(|cell| inline(cell)).collect(),
                    align,
                    rows,
                }),
            );
            self.list_indents.clear();
            return end;
        }

        if trimmed.is_empty() {
            self.close(i);
            return i + 1;
        }

        // A setext heading: a paragraph underlined with `===` or `---`.
        if indent < 4
            && let Open::Paragraph { .. } = self.open
            && let Some(level) = setext_level(trimmed)
        {
            let Open::Paragraph { start, lines } = std::mem::replace(&mut self.open, Open::None)
            else {
                unreachable!()
            };
            let spans = inline(&markdown::join_lines(&lines));
            self.push(
                start..i + 1,
                Kind::Heading {
                    level,
                    spans,
                    anchor: String::new(),
                },
            );
            self.list_indents.clear();
            return i + 1;
        }

        if markdown::is_rule(trimmed) {
            self.close(i);
            self.push(i..i + 1, Kind::Rule);
            self.list_indents.clear();
            return i + 1;
        }

        if let Some((level, text)) = markdown::heading_level(trimmed) {
            self.close(i);
            self.push(
                i..i + 1,
                Kind::Heading {
                    level,
                    spans: inline(text),
                    anchor: String::new(),
                },
            );
            self.list_indents.clear();
            return i + 1;
        }

        if trimmed.starts_with('<') && self.html(i, trimmed) {
            return i + 1;
        }

        if let Some((marker, rest)) = markdown::list_marker(trimmed) {
            self.close(i);
            let depth = self.list_depth(indent);
            let (marker, rest) = match task(rest) {
                Some((checked, rest)) => (Marker::Task(checked), rest),
                None if marker == "•" => (Marker::Bullet, rest),
                None => (Marker::Number(marker), rest),
            };
            self.open = Open::Item {
                start: i,
                depth,
                marker,
                lines: vec![rest],
            };
            return i + 1;
        }

        if let Some(rest) = trimmed.strip_prefix('>') {
            self.close(i);
            self.open = Open::Quote {
                start: i,
                lines: vec![rest.strip_prefix(' ').unwrap_or(rest)],
            };
            self.list_indents.clear();
            return i + 1;
        }

        match &mut self.open {
            Open::Paragraph { lines, .. } => lines.push(line),
            Open::Item { lines, .. } => lines.push(trimmed),
            Open::None | Open::Quote { .. } => {
                if indent == 0 {
                    self.list_indents.clear();
                }
                self.open = Open::Paragraph {
                    start: i,
                    lines: vec![line],
                };
            }
        }
        i + 1
    }

    /// The nesting of a list item at `indent`: deeper than the item above when indented more.
    fn list_depth(&mut self, indent: usize) -> usize {
        while self.list_indents.last().is_some_and(|&top| top > indent) {
            self.list_indents.pop();
        }
        if self.list_indents.last() != Some(&indent) {
            self.list_indents.push(indent);
        }
        self.list_indents.len() - 1
    }

    /// An HTML line (`<div align="center">`, `<img …>`, `<h1>…</h1>`, `</p>`): `true` if handled.
    fn html(&mut self, i: usize, trimmed: &'a str) -> bool {
        let chars: Vec<char> = trimmed.chars().collect();
        let Some(tag) = markdown::tag_at(&chars, 0) else {
            return false;
        };
        let after = trimmed
            .char_indices()
            .nth(tag.end)
            .map_or(trimmed.len(), |(byte, _)| byte);
        let rest: &'a str = &trimmed[after..];
        let name = tag.name.as_str();
        match name {
            "div" | "p" | "center" | "section" | "header" | "footer" | "article" | "main"
            | "nav" | "figure" => {
                self.close(i);
                if tag.closing {
                    if let Some(at) = self.regions.iter().rposition(|(open, _)| open == name) {
                        self.regions.truncate(at);
                    }
                    return true;
                }
                let centered = name == "center"
                    || tag
                        .attribute("align")
                        .is_some_and(|align| align.eq_ignore_ascii_case("center"));
                self.regions.push((name.to_string(), centered));
                // Content on the same line: `<p align="center"><img …></p>`.
                let closing = format!("</{name}>");
                let content = rest.trim();
                let (content, closes) = match content.strip_suffix(closing.as_str()) {
                    Some(content) => (content.trim(), true),
                    None => (content, false),
                };
                if !content.is_empty() {
                    self.inline_line(i, content);
                    self.close(i + 1);
                }
                if closes {
                    self.regions.pop();
                }
                true
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if !tag.closing => {
                self.close(i);
                let level = name[1..].parse().unwrap_or(1);
                let closing = format!("</{name}>");
                let inner = rest.split(closing.as_str()).next().unwrap_or("");
                let centered = tag
                    .attribute("align")
                    .is_some_and(|align| align.eq_ignore_ascii_case("center"));
                self.regions.push((name.to_string(), centered));
                self.push(
                    i..i + 1,
                    Kind::Heading {
                        level,
                        spans: inline(inner.trim()),
                        anchor: String::new(),
                    },
                );
                self.regions.pop();
                true
            }
            "summary" if !tag.closing => {
                self.close(i);
                let inner = rest.split("</summary>").next().unwrap_or("");
                let mut spans = inline(inner.trim());
                for span in &mut spans {
                    span.style.bold = true;
                }
                self.push(i..i + 1, Kind::Paragraph(spans));
                true
            }
            "details" | "br" | "picture" | "source" | "tbody" | "thead" => {
                // Wrappers whose content follows on its own lines (or nothing): the tag line
                // itself shows nothing. A `<picture>` keeps its `<img>`.
                if name == "picture" || name == "source" {
                    let content = rest.trim();
                    if content.contains("<img") {
                        self.inline_line(i, content);
                        return true;
                    }
                }
                self.close(i);
                true
            }
            "hr" => {
                self.close(i);
                self.push(i..i + 1, Kind::Rule);
                true
            }
            "img" | "a" => {
                // A line of pictures (maybe linked): a paragraph that turns into a row of them.
                self.inline_line(i, trimmed);
                true
            }
            "table" | "tr" | "td" | "th" | "ul" | "ol" | "li" | "blockquote" | "pre" | "dl"
            | "dt" | "dd" | "figcaption" | "span" | "small" | "sub" | "sup" | "b" | "strong"
            | "i" | "em" => {
                // Other HTML reads as its text.
                let text = strip_tags(trimmed);
                if text.trim().is_empty() {
                    self.close(i);
                } else {
                    self.inline_line(i, trimmed);
                }
                true
            }
            _ => false,
        }
    }

    /// A line of text (inline HTML maybe) into the open paragraph.
    fn inline_line(&mut self, i: usize, text: &'a str) {
        match &mut self.open {
            Open::Paragraph { lines, .. } => lines.push(text),
            _ => {
                self.close(i);
                self.open = Open::Paragraph {
                    start: i,
                    lines: vec![text],
                };
            }
        }
    }

    /// Ends the block being collected; `end` — the line after it.
    fn close(&mut self, end: usize) {
        match std::mem::replace(&mut self.open, Open::None) {
            Open::None => {}
            Open::Paragraph { start, lines } => {
                let end = start + lines.len();
                let text = markdown::join_lines(&lines);
                match images_only(&text) {
                    Some(images) => self.push(start..end, Kind::Images(images)),
                    None => {
                        let spans = inline(&text);
                        if spans.iter().any(|span| !span.text.trim().is_empty()) {
                            self.push(start..end, Kind::Paragraph(spans));
                        }
                    }
                }
            }
            Open::Item {
                start,
                depth,
                marker,
                lines,
            } => {
                let end = start + lines.len();
                let spans = inline(&markdown::join_lines(&lines));
                self.push(
                    start..end,
                    Kind::Item {
                        depth,
                        marker,
                        spans,
                    },
                );
            }
            Open::Quote { start, lines } => {
                let end = (start + lines.len()).min(end.max(start + 1));
                let first = lines.iter().position(|line| !line.trim().is_empty());
                let alert = first.and_then(|first| {
                    AlertKind::from_marker(lines[first]).map(|kind| (first, kind))
                });
                let kind = match alert {
                    Some((first, kind)) => Kind::Alert {
                        kind,
                        blocks: parse_lines(&lines[first + 1..], self.offset + start + first + 1),
                    },
                    None => Kind::Quote(parse_lines(&lines, self.offset + start)),
                };
                self.push(start..end, kind);
            }
        }
    }
}
