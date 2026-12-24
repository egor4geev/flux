//! Drawing the blocks: selectable text, marks, clickable links, flow chips.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{AnyElement, ElementId, FontStyle, FontWeight, Hsla, TextRun, div, font, px};

use crate::api::CodeBlock;
use crate::components::{self as ui, RADIUS_SM};
use crate::icons;
use crate::links::Target;
use crate::model::markdown::{Block, Span, is_web_link};
use crate::selection::{Collect, Joint};
use crate::theme::{self, Theme, UiColors};
use crate::ui::markdown::{Marks, TextIds, chat_code_block, code_block, render_table};

// --- Drawing ---

/// The blocks as a column of elements: prose in the UI font, code in the code font with syntax
/// colors. `color` is the color of regular text.
pub fn render(blocks: &[Block], color: Hsla, theme: &Theme) -> AnyElement {
    render_blocks(blocks, color, theme, None, None, None)
}

/// As [`render`], in the look of Claude's chat: a code block is a card with its language and a copy
/// button in a header, inline code is a lighter pill. `id` keeps the buttons' ids apart from those
/// of other blocks in the window. `marks` — the matches of a search to mark (the chat's ⌘F, part
/// 10.2), in the texts [`block_texts`](crate::model::markdown::block_texts) lists, in that order. The texts are selectable with the
/// mouse: `select` numbers them in drawing order, marks the selection and records where they were
/// laid out ([`crate::selection`]).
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
pub(in crate::ui::markdown) fn clickable(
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
    // The word being typed isn't a link before it is whole.
    let typed = spans.iter().any(|span| span.style.hidden);
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let range = start..start + span.text.len();
        start = range.end;
        if let Some(url) = span.target.as_ref().filter(|url| is_web_link(url)) {
            targets.push((range, Target::Url(url.clone())));
        } else if span.style.code || span.style.link {
            code.push(range);
        } else {
            for found in crate::links::web_links(&span.text) {
                if typed && found.end == span.text.len() {
                    continue;
                }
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
    targets.extend(crate::links::plugin_targets(&text, &taken));
    targets.sort_by_key(|(range, _)| range.start);
    let Some((select, joint, marker)) = select else {
        return crate::links::clickable_text(id, text.into(), runs, targets, ui.accent_text);
    };
    let (index, runs) = select.text(&text, runs, joint, marker);
    let (element, layout) =
        crate::links::clickable_text_laid(id, text.into(), runs, targets, ui.accent_text);
    select.wrap(index, &layout, element)
}

/// Spans as the text and the runs of styled text; in the chat (`chat`), inline code is a lighter,
/// accent-tinted pill.
pub fn styled_parts(
    spans: &[Span],
    color: Hsla,
    ui: UiColors,
    weight: FontWeight,
    chat: bool,
    marks: Option<&Marks>,
) -> (String, Vec<TextRun>) {
    let mut text = String::new();
    let mut shown = 0;
    let mut runs = Vec::with_capacity(spans.len());
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let style = span.style;
        let mut run_font = font(if style.code {
            theme::code_font()
        } else {
            theme::ui_font()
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
            color: if style.hidden {
                gpui::transparent_black()
            } else if style.link {
                ui.accent_text
            } else if style.code {
                code_color
            } else {
                color
            },
            background_color: if style.hidden {
                None
            } else if style.kbd {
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
        if !style.hidden {
            shown = text.len();
        }
    }
    let runs = match marks {
        // What isn't drawn yet isn't found either.
        Some(marks) => marks.mark(&text[..shown], runs),
        None => runs,
    };
    (text, runs)
}
