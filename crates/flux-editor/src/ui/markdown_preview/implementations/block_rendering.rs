//! Drawing the blocks: a block in the column, headings, list items, quotes and alerts.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, ElementId, FontWeight, Window, div, px};

use crate::model::markdown_preview::{AlertKind, DocBlock, Kind, Marker, heading_size, spacing};
use crate::ui::markdown_preview::{
    COLUMN_MAX_WIDTH, Ctx, INSET_BOTTOM, INSET_TOP, INSET_X, Place, doc_text, render_images,
    render_table, toggle_task,
};
use flux_base::components::{self as ui, CheckState};
use flux_base::icons::icon;
use flux_base::markdown::{self, Span};
use flux_base::theme::{Theme, UiColors};

/// Body text.
pub(in crate::ui::markdown_preview) const TEXT_SIZE: f32 = 14.;

pub(in crate::ui::markdown_preview) const TEXT_LINE: f32 = 22.5;

/// A level of list nesting: the markers stand in it, `MARKER_GAP` before the text.
const LIST_INDENT: f32 = 22.;
const MARKER_GAP: f32 = 6.;

/// The line at a quote's left and the space after it.
const QUOTE_LINE: f32 = 3.;
const QUOTE_INSET: f32 = 14.;

/// One item of the preview's list: a block in the column.
pub(in crate::ui::markdown_preview) fn render_item(
    ctx: &Rc<Ctx>,
    index: usize,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let blocks = &ctx.doc.blocks;
    let Some(block) = blocks.get(index) else {
        return div().into_any_element();
    };
    let (top, bottom) = spacing(blocks, index);
    let place = Place {
        item: index,
        id: 0,
        room: ctx.column(),
        color: Theme::ui(cx).foreground,
    };
    let page_top = if index == 0 { INSET_TOP } else { 0. };
    let page_bottom = if index + 1 == blocks.len() {
        INSET_BOTTOM
    } else {
        0.
    };
    div()
        .id(ElementId::NamedInteger(
            "markdown-block".into(),
            index as u64,
        ))
        .w_full()
        .px(px(INSET_X))
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(COLUMN_MAX_WIDTH))
                .pt(px(top + page_top))
                .pb(px(bottom + page_bottom))
                .child(render_block(block, place, ctx, window, cx)),
        )
        .into_any_element()
}

fn render_block(
    block: &DocBlock,
    place: Place,
    ctx: &Rc<Ctx>,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let theme = Theme::get(cx);
    let ui = theme.ui;
    let id = element_id(place.id);
    let element = match &block.kind {
        Kind::Heading { level, spans, .. } => heading(*level, spans, place, ctx, ui),
        Kind::Paragraph(spans) => {
            doc_text(id, spans, place.color, FontWeight::NORMAL, ctx, ui).into_any_element()
        }
        Kind::Item {
            depth,
            marker,
            spans,
        } => {
            let text = doc_text(id, spans, place.color, FontWeight::NORMAL, ctx, ui);
            let line = block.lines.start;
            item(
                *depth,
                item_marker(marker, *depth, line, place, ctx, ui),
                text,
            )
        }
        Kind::Quote(blocks) => quote(blocks, None, place, ctx, window, cx),
        Kind::Alert { kind, blocks } => quote(blocks, Some(*kind), place, ctx, window, cx),
        Kind::Code(code) => markdown::page_code_block(code, theme, element_id(place.id + 1000)),
        Kind::Table(table) => render_table(table, place, ctx, ui, window),
        Kind::Rule => div().h(px(1.)).bg(ui.divider).into_any_element(),
        Kind::Images(images) => render_images(images, block.centered, place, ctx, ui),
    };
    if !block.centered {
        return element;
    }
    // Centered text keeps its block's width; a table is narrower than the page, a row of pictures
    // centers itself.
    let table = matches!(block.kind, Kind::Table(_));
    div()
        .w_full()
        .text_center()
        .when(table, |row| row.flex().justify_center())
        .child(element)
        .into_any_element()
}

fn heading(level: u8, spans: &[Span], place: Place, ctx: &Rc<Ctx>, ui: UiColors) -> AnyElement {
    let (size, line) = heading_size(level);
    let color = if level >= 6 {
        ui.text_muted
    } else {
        place.color
    };
    let id = element_id(place.id);
    div()
        .text_size(px(size))
        .line_height(px(line))
        .child(doc_text(id, spans, color, FontWeight::SEMIBOLD, ctx, ui))
        .into_any_element()
}

/// A list item: its marker in the margin, the text beside it.
fn item(depth: usize, marker: AnyElement, text: AnyElement) -> AnyElement {
    div()
        .flex()
        .pl(px(depth as f32 * LIST_INDENT))
        .child(marker)
        .child(div().flex_1().min_w_0().child(text))
        .into_any_element()
}

/// `line` — the item's line in the source: a task's box edits it.
fn item_marker(
    marker: &Marker,
    depth: usize,
    line: usize,
    place: Place,
    ctx: &Rc<Ctx>,
    ui: UiColors,
) -> AnyElement {
    let text = match marker {
        Marker::Bullet => match depth % 3 {
            0 => "•",
            1 => "◦",
            _ => "▪",
        }
        .to_string(),
        Marker::Number(number) => number.clone(),
        Marker::Task(checked) => {
            let editor = ctx.editor.clone();
            let check = CheckState::from_bool(*checked);
            return div()
                .flex_none()
                .h(px(TEXT_LINE))
                .pl(px(2.))
                .pr(px(8.))
                .flex()
                .items_center()
                .child(
                    ui::checkbox(element_id(place.id + 900), check, ui).on_click(
                        move |_, _, cx| {
                            if let Some(editor) = editor.upgrade() {
                                editor.update(cx, |editor, cx| toggle_task(editor, line, cx));
                            }
                        },
                    ),
                )
                .into_any_element();
        }
    };
    div()
        .flex_none()
        .min_w(px(LIST_INDENT))
        .pr(px(MARKER_GAP))
        .flex()
        .justify_end()
        .text_color(place.color)
        .child(text)
        .into_any_element()
}

/// The blocks beside a line, quieter than the page: a quote, or an alert under its title.
fn quote(
    blocks: &[DocBlock],
    alert: Option<AlertKind>,
    place: Place,
    ctx: &Rc<Ctx>,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let title = alert.map(|kind| {
        let color = kind.color(&ui);
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .mb(px(3.))
            .text_color(color)
            .font_weight(FontWeight::SEMIBOLD)
            .child(icon(kind.icon(), color).size(px(16.)))
            .child(kind.title())
    });
    div()
        .border_l(px(QUOTE_LINE))
        .border_color(alert.map_or(ui.divider, |kind| kind.color(&ui)))
        .pl(px(QUOTE_INSET))
        .py(px(2.))
        .children(title)
        .children(blocks.iter().enumerate().map(|(n, inner)| {
            let (top, bottom) = spacing(blocks, n);
            let place = Place {
                id: nested_id(place.id, n),
                room: place.room - QUOTE_LINE - QUOTE_INSET,
                color: ui.text_soft,
                ..place
            };
            div()
                .pt(px(top))
                .pb(px(bottom))
                .child(render_block(inner, place, ctx, window, cx))
        }))
        .into_any_element()
}

pub(in crate::ui::markdown_preview) fn element_id(n: u64) -> ElementId {
    ElementId::NamedInteger("markdown".into(), n)
}

/// The id base of the `n`-th block inside a quote whose base is `id`: a range of its own, whatever
/// the nesting.
fn nested_id(id: u64, n: usize) -> u64 {
    ((id >> 20) * 1024 + n as u64 + 1) << 20
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_in_quotes_have_ids_of_their_own() {
        let first = nested_id(0, 0);
        let second = nested_id(0, 1);
        let inner = nested_id(first, 0);
        assert!(first != second && second != inner && first != inner);
        assert!(nested_id(inner, 5) != nested_id(second, 5));
    }
}
