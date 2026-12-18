//! Parsing the Markdown into blocks: lines, inline text, tasks, pictures.

use crate::base::markdown::{self, CodeBlock, Span, Tag};
use crate::editor::ui::markdown_preview::{
    Dimension, Doc, DocBlock, Image, Kind, Open, Parser, assign_anchors,
};

/// Parses a Markdown document into the preview's blocks.
pub fn parse_document(text: &str) -> Doc {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::new();
    let mut first = 0;
    // YAML front matter (`---` … `---` at the very top): shown as YAML, as GitHub shows it.
    if lines.first().is_some_and(|line| line.trim_end() == "---")
        && let Some(end) = lines
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, line)| matches!(line.trim_end(), "---" | "..."))
            .map(|(index, _)| index)
        && end > 1
    {
        blocks.push(DocBlock {
            lines: 0..end + 1,
            centered: false,
            kind: Kind::Code(CodeBlock {
                language: Some("yaml".to_string()),
                text: lines[1..end].join("\n"),
                highlights: Vec::new(),
            }),
        });
        first = end + 1;
    }
    blocks.extend(parse_lines(&lines[first..], first));
    assign_anchors(&mut blocks);
    Doc { blocks }
}

/// The blocks of `lines`, whose first one is line `offset` of the document.
pub(in crate::editor::ui::markdown_preview) fn parse_lines(
    lines: &[&str],
    offset: usize,
) -> Vec<DocBlock> {
    let mut parser = Parser {
        lines,
        offset,
        blocks: Vec::new(),
        open: Open::None,
        regions: Vec::new(),
        list_indents: Vec::new(),
    };
    parser.run();
    parser.blocks
}

/// Starts of blocks: what ends a quote's lazy continuation.
pub(in crate::editor::ui::markdown_preview) fn starts_block(trimmed: &str) -> bool {
    markdown::fence_start(trimmed).is_some()
        || markdown::is_rule(trimmed)
        || markdown::heading_level(trimmed).is_some()
        || markdown::list_marker(trimmed).is_some()
        || trimmed.starts_with('<')
}

/// The inline markup of a document's text.
pub(in crate::editor::ui::markdown_preview) fn inline(text: &str) -> Vec<Span> {
    markdown::parse_inline_document(text)
}

/// `===` (a level 1 heading) or `---` (level 2) under a paragraph.
pub(in crate::editor::ui::markdown_preview) fn setext_level(trimmed: &str) -> Option<u8> {
    let line = trimmed.trim_end();
    if !line.is_empty() && line.chars().all(|c| c == '=') {
        Some(1)
    } else if line.len() >= 2 && line.chars().all(|c| c == '-') {
        Some(2)
    } else {
        None
    }
}

/// A task item's box: `[ ] text`, `[x] text` → checked, the text.
pub(in crate::editor::ui::markdown_preview) fn task(rest: &str) -> Option<(bool, &str)> {
    let checked = match rest.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let after = &rest[3..];
    (after.is_empty() || after.starts_with(' ')).then(|| (checked, after.trim_start()))
}

/// The text of HTML without its tags.
pub(in crate::editor::ui::markdown_preview) fn strip_tags(html: &str) -> String {
    let chars: Vec<char> = html.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<'
            && let Some(tag) = markdown::tag_at(&chars, i)
        {
            i = tag.end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The pictures of a paragraph made of nothing else (`![a](x.png) ![b](y.png)`, `<img>`, linked
/// pictures, line breaks between them).
pub(in crate::editor::ui::markdown_preview) fn images_only(text: &str) -> Option<Vec<Image>> {
    let chars: Vec<char> = text.chars().collect();
    let mut images = Vec::new();
    let mut link: Option<String> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '\u{a0}' {
            i += 1;
            continue;
        }
        if c == '&'
            && let Some((decoded, next)) = markdown::entity(&chars, i)
            && decoded.is_whitespace()
        {
            i = next;
            continue;
        }
        if c == '!' && chars.get(i + 1) == Some(&'[') {
            let (label, next) = markdown::link(&chars, i + 1)?;
            let target = markdown::link_target(&chars, label.end, next)?;
            let alt: String = chars[label].iter().collect();
            images.push(Image {
                src: target,
                alt: alt.trim().to_string(),
                width: None,
                height: None,
                link: link.clone(),
                size: None,
            });
            i = next;
            continue;
        }
        if c == '[' && chars.get(i + 1) == Some(&'!') {
            // [![alt](src)](link): the picture inside, the link around it.
            let (label, next) = markdown::link(&chars, i)?;
            let target = markdown::link_target(&chars, label.end, next);
            let inner: String = chars[label].iter().collect();
            let mut inner_images = images_only(&inner)?;
            for image in &mut inner_images {
                image.link = target.clone();
            }
            images.extend(inner_images);
            i = next;
            continue;
        }
        if c == '<' {
            let tag = markdown::tag_at(&chars, i)?;
            match (tag.name.as_str(), tag.closing) {
                ("img", false) => images.push(image_of(&tag, link.clone())?),
                ("a", false) => link = tag.attribute("href").map(str::to_string),
                ("a", true) => link = None,
                ("br" | "picture" | "source" | "p" | "div" | "span", _) => {}
                _ => return None,
            }
            i = tag.end;
            continue;
        }
        return None;
    }
    (!images.is_empty()).then_some(images)
}

/// An `<img>` tag as a picture.
fn image_of(tag: &Tag, link: Option<String>) -> Option<Image> {
    let src = tag.attribute("src")?.trim().to_string();
    (!src.is_empty()).then(|| Image {
        src,
        alt: tag.attribute("alt").unwrap_or("").trim().to_string(),
        width: tag.attribute("width").and_then(Dimension::parse),
        height: tag.attribute("height").and_then(Dimension::parse).and_then(
            |height| match height {
                Dimension::Pixels(pixels) => Some(pixels),
                Dimension::Percent(_) => None,
            },
        ),
        link,
        size: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::settings::MarkdownLayout;
    use crate::editor::ui::markdown_preview::{AlertKind, MarkdownState, Marker, block_at_line};
    use std::ops::Range;

    fn kinds(doc: &Doc) -> Vec<&'static str> {
        doc.blocks
            .iter()
            .map(|block| match &block.kind {
                Kind::Heading { .. } => "heading",
                Kind::Paragraph(_) => "paragraph",
                Kind::Item { .. } => "item",
                Kind::Quote(_) => "quote",
                Kind::Alert { .. } => "alert",
                Kind::Code(_) => "code",
                Kind::Table(_) => "table",
                Kind::Rule => "rule",
                Kind::Images(_) => "images",
            })
            .collect()
    }

    fn text(spans: &[Span]) -> String {
        spans.iter().map(|span| span.text.as_str()).collect()
    }

    #[test]
    fn blocks_know_their_source_lines() {
        let doc = parse_document(
            "# Title\n\nFirst line\nsecond line\n\n- one\n- two\n  more\n\n```rust\nfn x() {}\n```\n\n---\n| a | b |\n|---|---|\n| 1 | 2 |\n",
        );
        assert_eq!(
            kinds(&doc),
            [
                "heading",
                "paragraph",
                "item",
                "item",
                "code",
                "rule",
                "table"
            ]
        );
        let lines: Vec<Range<usize>> = doc.blocks.iter().map(|block| block.lines.clone()).collect();
        assert_eq!(lines, [0..1, 2..4, 5..6, 6..8, 9..12, 13..14, 14..17]);
    }

    #[test]
    fn the_editor_line_maps_to_its_block() {
        let doc = parse_document("# A\n\npara one\npara two\n\n## B\n\ntext\n");
        // Line 2 starts the paragraph; line 3 is its middle; line 4 (blank) belongs to the next.
        assert_eq!(block_at_line(&doc.blocks, 0.), Some((0, 0.)));
        assert_eq!(block_at_line(&doc.blocks, 2.), Some((1, 0.)));
        assert_eq!(block_at_line(&doc.blocks, 3.), Some((1, 0.5)));
        assert_eq!(block_at_line(&doc.blocks, 4.), Some((2, 0.)));
        assert_eq!(block_at_line(&doc.blocks, 7.), Some((3, 0.)));
        assert_eq!(block_at_line(&doc.blocks, 40.), Some((3, 1.)));
        assert_eq!(block_at_line(&[], 1.), None);
    }

    #[test]
    fn headings_get_github_anchors() {
        let doc = parse_document("# Get started\n## Keys & shortcuts\n# Get started\nTitle\n===\n");
        let anchors: Vec<String> = doc
            .blocks
            .iter()
            .filter_map(|block| match &block.kind {
                Kind::Heading { anchor, level, .. } => Some(format!("{level}:{anchor}")),
                _ => None,
            })
            .collect();
        assert_eq!(
            anchors,
            [
                "1:get-started",
                "2:keys--shortcuts",
                "1:get-started-1",
                "1:title"
            ]
        );
    }

    #[test]
    fn readme_html_becomes_centered_pictures_and_keys() {
        let doc = parse_document(
            "<div align=\"center\">\n\n<img src=\"docs/icon.png\" width=\"112\" alt=\"Flux\">\n\n# Flux\n\n![status](https://img.shields.io/x) ![l](https://img.shields.io/y)\n\n</div>\n\n<p align=\"center\">\n  <img src=\"docs/editor.png\" alt=\"Editor\" width=\"100%\">\n</p>\n\nPress <kbd>⌘</kbd><kbd>P</kbd> to find a file.\n",
        );
        assert_eq!(
            kinds(&doc),
            ["images", "heading", "images", "images", "paragraph"]
        );
        assert!(doc.blocks[..4].iter().all(|block| block.centered));
        assert!(!doc.blocks[4].centered);
        let Kind::Images(icon) = &doc.blocks[0].kind else {
            unreachable!()
        };
        assert_eq!(icon[0].src, "docs/icon.png");
        assert_eq!(icon[0].width, Some(Dimension::Pixels(112.)));
        let Kind::Images(badges) = &doc.blocks[2].kind else {
            unreachable!()
        };
        assert_eq!(badges.len(), 2);
        let Kind::Images(editor) = &doc.blocks[3].kind else {
            unreachable!()
        };
        assert_eq!(editor[0].width, Some(Dimension::Percent(100.)));
        let Kind::Paragraph(spans) = &doc.blocks[4].kind else {
            unreachable!()
        };
        let keys: Vec<&str> = spans
            .iter()
            .filter(|span| span.style.kbd)
            .map(|span| span.text.trim_matches('\u{2009}'))
            .collect();
        assert_eq!(keys, ["⌘", "P"]);
        assert_eq!(
            text(spans).replace('\u{2009}', ""),
            "Press ⌘P to find a file."
        );
    }

    #[test]
    fn same_line_html_blocks_close_their_region() {
        let doc = parse_document(
            "<p align=\"center\"><img src=\"a.png\"></p>\n\nText after.\n\n<h1 align=\"center\">Big</h1>\n",
        );
        assert_eq!(kinds(&doc), ["images", "paragraph", "heading"]);
        assert!(doc.blocks[0].centered);
        assert!(!doc.blocks[1].centered);
        assert!(doc.blocks[2].centered);
    }

    #[test]
    fn alerts_quotes_and_tasks() {
        let doc = parse_document(
            "> [!NOTE]\n> Flux is early.\n\n> A quote\nlazily continued\n> - item\n\n- [ ] todo\n- [x] done\n  - nested\n",
        );
        assert_eq!(kinds(&doc), ["alert", "quote", "item", "item", "item"]);
        let Kind::Alert { kind, blocks } = &doc.blocks[0].kind else {
            unreachable!()
        };
        assert_eq!(*kind, AlertKind::Note);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].lines, 1..2);
        let Kind::Quote(inner) = &doc.blocks[1].kind else {
            unreachable!()
        };
        assert_eq!(inner.len(), 2);
        assert_eq!(doc.blocks[1].lines, 3..6);
        let markers: Vec<(usize, Marker)> = doc.blocks[2..]
            .iter()
            .map(|block| match &block.kind {
                Kind::Item { depth, marker, .. } => (*depth, marker.clone()),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            markers,
            [
                (0, Marker::Task(false)),
                (0, Marker::Task(true)),
                (1, Marker::Bullet)
            ]
        );
    }

    #[test]
    fn comments_front_matter_and_setext() {
        let doc = parse_document(
            "---\ntitle: x\n---\n<!-- hidden\nstill hidden -->\nHeading\n-------\n\n<details>\n<summary>More</summary>\n\nInside\n\n</details>\n",
        );
        assert_eq!(kinds(&doc), ["code", "heading", "paragraph", "paragraph"]);
        assert_eq!(doc.blocks[0].lines, 0..3);
        assert_eq!(doc.blocks[1].lines, 5..7);
        let Kind::Paragraph(summary) = &doc.blocks[2].kind else {
            unreachable!()
        };
        assert!(summary.iter().all(|span| span.style.bold));
    }

    #[test]
    fn an_edit_splices_only_the_changed_blocks() {
        let mut state =
            MarkdownState::new("# A\n\none\n\ntwo\n\nthree\n", None, MarkdownLayout::Split);
        assert_eq!(state.list.item_count(), 4);
        state.replace(parse_document(
            "# A\n\none\n\ntwo, longer\nand more\n\nthree\n",
        ));
        assert_eq!(state.list.item_count(), 4);
        assert_eq!(state.doc.blocks[3].lines, 7..8);
        state.replace(parse_document("# A\n\none\n"));
        assert_eq!(state.list.item_count(), 2);
    }
}
