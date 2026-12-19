//! Drawing the blocks: selectable text, marks, clickable links, flow chips.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, ElementId, FontStyle, FontWeight, Hsla, TextRun, div, font, px};

use crate::base::api::CodeBlock;
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons;
use crate::base::links::Target;
use crate::base::selection::{Collect, Joint};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::ui::markdown::{
    Block, Marks, Span, TextIds, chat_code_block, code_block, render_table,
};

// --- Drawing ---

/// The blocks as a column of elements: prose in the UI font, code in the code font with syntax
/// colors. `color` is the color of regular text.
pub fn render(blocks: &[Block], color: Hsla, theme: &Theme) -> AnyElement {
    render_blocks(blocks, color, theme, None, None, None)
}

/// As [`render`], in the look of Claude's chat: a code block is a card with its language and a copy
/// button in a header, inline code is a lighter pill. `id` keeps the buttons' ids apart from those
/// of other blocks in the window. `marks` — the matches of a search to mark (the chat's ⌘F, part
/// 10.2), in the texts [`block_texts`] lists, in that order. The texts are selectable with the
/// mouse: `select` numbers them in drawing order, marks the selection and records where they were
/// laid out ([`crate::base::selection`]).
pub fn render_selectable(
    blocks: &[Block],
    color: Hsla,
    theme: &Theme,
    id: impl Into<gpui::SharedString>,
    marks: Option<&Marks>,
    select: &Collect,
) -> AnyElement {
    render_blocks(blocks, color, theme, Some(id.into()), marks, Some(select))
}

/// As [`render`], the texts selectable with the mouse as in [`render_selectable`], in the plain
/// look: a code block of a plugin's conversation.
pub fn render_with_selection(
    blocks: &[Block],
    color: Hsla,
    theme: &Theme,
    select: &Collect,
) -> AnyElement {
    render_blocks(blocks, color, theme, None, None, Some(select))
}

/// The texts the blocks draw, in the order they are drawn (tables row by row, code blocks as their
/// lines): what a search counts its matches in, so [`Marks`] mark the same ones.
pub fn block_texts(blocks: &[Block]) -> Vec<String> {
    let spans_text = |spans: &[Span]| {
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    let mut texts = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(spans) | Block::Heading(spans) | Block::Quote(spans) => {
                texts.push(spans_text(spans))
            }
            Block::Item { spans, .. } => texts.push(spans_text(spans)),
            Block::Code(code) => texts.push(code.text.clone()),
            Block::Table(table) => {
                for row in std::iter::once(&table.header).chain(&table.rows) {
                    texts.extend(row.iter().map(|cell| spans_text(cell)));
                }
            }
            Block::Rule => {}
        }
    }
    texts
}

/// Where `needle` (lowercase chars) occurs in `text`, case-insensitively, without overlaps: byte
/// ranges of `text`.
pub fn occurrences(text: &str, needle: &[char]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let mut index = 0;
    while index + needle.len() <= chars.len() {
        if needle
            .iter()
            .enumerate()
            .all(|(offset, &n)| same(chars[index + offset].1, n))
        {
            let start = chars[index].0;
            let end = chars
                .get(index + needle.len())
                .map_or(text.len(), |(byte, _)| *byte);
            found.push(start..end);
            index += needle.len();
        } else {
            index += 1;
        }
    }
    found
}

fn render_blocks(
    blocks: &[Block],
    color: Hsla,
    theme: &Theme,
    copy: Option<gpui::SharedString>,
    marks: Option<&Marks>,
    select: Option<&Collect>,
) -> AnyElement {
    let ui = theme.ui;
    // The chat's look (copyable blocks are Claude's text).
    let chat = copy.is_some();
    let texts = TextIds(copy.clone());
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(blocks.iter().enumerate().map(|(index, block)| {
            // A list item right after another starts a new line in a copy, not a new block.
            let joint = match (block, index.checked_sub(1).map(|before| &blocks[before])) {
                (Block::Item { .. }, Some(Block::Item { .. })) => Joint::Line,
                _ => Joint::Block,
            };
            let marker = match block {
                Block::Item { marker, .. } => Some(marker.as_str()),
                _ => None,
            };
            let text = |spans: &[Span], color: Hsla, weight: FontWeight| {
                let (text, runs) = styled_parts(spans, color, ui, weight, chat, marks);
                let select = select.map(|select| (select, joint, marker));
                clickable(texts.id(index, 0), text, runs, spans, ui, select)
            };
            match block {
                Block::Paragraph(spans) => div()
                    .child(text(spans, color, FontWeight::NORMAL))
                    .into_any_element(),
                Block::Heading(spans) => div()
                    .child(text(spans, color, FontWeight::SEMIBOLD))
                    .into_any_element(),
                Block::Item {
                    depth,
                    marker,
                    spans,
                } => div()
                    .flex()
                    .gap_1p5()
                    .pl(px(*depth as f32 * 14.))
                    .child(div().flex_none().text_color(ui.dim).child(marker.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(text(spans, color, FontWeight::NORMAL)),
                    )
                    .into_any_element(),
                Block::Quote(spans) => div()
                    .pl_2()
                    .border_l_2()
                    .border_color(ui.divider)
                    .child(text(spans, ui.text_muted, FontWeight::NORMAL))
                    .into_any_element(),
                // A workflow the builder chat proposed (`flows::view::builder_chat`): a line in
                // place of the JSON; Flux's note under the message says what came of it.
                Block::Code(code) if chat && code.language.as_deref() == Some(FLOW_BLOCK_LANG) => {
                    flow_block_chip(code, ui)
                }
                Block::Code(code) => match &copy {
                    Some(prefix) => chat_code_block(
                        code,
                        theme,
                        ElementId::NamedInteger(prefix.clone(), index as u64),
                        marks,
                        select,
                    ),
                    None => code_block(code, theme, select),
                },
                Block::Rule => ui::divider(ui).into_any_element(),
                Block::Table(table) => {
                    render_table(table, color, ui, chat, marks, &texts, index, select)
                }
            }
        }))
        .into_any_element()
}

/// The info string of a builder chat's workflow block.
const FLOW_BLOCK_LANG: &str = "flux-flow";

/// A builder chat's workflow block, folded: one line instead of a wall of JSON.
fn flow_block_chip(code: &CodeBlock, ui: UiColors) -> AnyElement {
    let lines = code.text.lines().count();
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .px_2()
        .py_1()
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.divider)
        .bg(ui.input_background)
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(icons::icon(icons::IconName::Flows, ui.accent_text).size(px(12.)))
        .child(crate::i18n::trn(
            lines,
            "Workflow · {n} line of JSON",
            "Workflow · {n} lines of JSON",
        ))
        .into_any_element()
}

/// Text whose links click: the spans' web links and bare `https://…` addresses (outside code)
/// open in the browser, the plugins' links go to their plugins.
pub(in crate::base::ui::markdown) fn clickable(
    id: ElementId,
    text: String,
    runs: Vec<TextRun>,
    spans: &[Span],
    ui: UiColors,
    select: Option<(&Collect, Joint, Option<&str>)>,
) -> AnyElement {
    let mut targets = Vec::new();
    let mut code = Vec::new();
    let mut start = 0;
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let range = start..start + span.text.len();
        start = range.end;
        if let Some(url) = span.target.as_ref().filter(|url| is_web_link(url)) {
            targets.push((range, Target::Url(url.clone())));
        } else if span.style.code || span.style.link {
            code.push(range);
        } else {
            for found in crate::base::links::web_links(&span.text) {
                let url = span.text[found.clone()].to_string();
                targets.push((
                    range.start + found.start..range.start + found.end,
                    Target::Url(url),
                ));
            }
        }
    }
    let taken: Vec<Range<usize>> = targets
        .iter()
        .map(|(range, _)| range.clone())
        .chain(code)
        .collect();
    targets.extend(crate::base::links::plugin_targets(&text, &taken));
    targets.sort_by_key(|(range, _)| range.start);
    let Some((select, joint, marker)) = select else {
        return crate::base::links::clickable_text(id, text.into(), runs, targets, ui.accent_text);
    };
    let (index, runs) = select.text(&text, runs, joint, marker);
    let (element, layout) =
        crate::base::links::clickable_text_laid(id, text.into(), runs, targets, ui.accent_text);
    select.wrap(index, &layout, element)
}

/// A target the browser opens.
pub(crate) fn is_web_link(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

/// Spans as the text and the runs of styled text; in the chat (`chat`), inline code is a lighter,
/// accent-tinted pill.
pub(crate) fn styled_parts(
    spans: &[Span],
    color: Hsla,
    ui: UiColors,
    weight: FontWeight,
    chat: bool,
    marks: Option<&Marks>,
) -> (String, Vec<TextRun>) {
    let mut text = String::new();
    let mut runs = Vec::with_capacity(spans.len());
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let style = span.style;
        let mut run_font = font(if style.code {
            theme::code_font()
        } else {
            theme::UI_FONT
        });
        run_font.weight = if style.bold {
            FontWeight::BOLD
        } else if style.kbd {
            FontWeight::MEDIUM
        } else {
            weight
        };
        if style.italic {
            run_font.style = FontStyle::Italic;
        }
        let code_color = if chat {
            ui.accent_text.blend(UiColors::tint(ui.foreground, 0.55))
        } else {
            color
        };
        runs.push(TextRun {
            len: span.text.len(),
            font: run_font,
            color: if style.link {
                ui.accent_text
            } else if style.code {
                code_color
            } else {
                color
            },
            background_color: if style.kbd {
                Some(ui.keycap)
            } else {
                style.code.then(|| UiColors::tint(ui.foreground, 0.08))
            },
            underline: None,
            strikethrough: style.strike.then(|| gpui::StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        });
        text.push_str(&span.text);
    }
    let runs = match marks {
        Some(marks) => marks.mark(&text, runs),
        None => runs,
    };
    (text, runs)
}
