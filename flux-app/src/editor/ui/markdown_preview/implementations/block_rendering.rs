//! Drawing the blocks: spacing, items, markers, tables.

use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ElementId, FontWeight, Hsla, InteractiveText, SharedString, StyledText, div,
    px,
};

use crate::base::components::{self as ui, CheckState, RADIUS_SM};
use crate::base::icons::icon;
use crate::base::links;
use crate::base::markdown::{self, Align, Span, Table};
use crate::base::theme::{Theme, UiColors};
use crate::editor::model::markdown_preview::{Destination, DocBlock, Kind, Marker, resolve};
use crate::editor::ui::markdown_preview::{
    COLUMN_MAX_WIDTH, Ctx, INSET_BOTTOM, INSET_TOP, INSET_X, Target, render_images, toggle_task,
};

/// Body text.
pub(in crate::editor::ui::markdown_preview) const TEXT_SIZE: f32 = 14.;

pub(in crate::editor::ui::markdown_preview) const TEXT_LINE: f32 = 23.;

/// A level of list nesting.
const LIST_INDENT: f32 = 22.;

/// The space above and under a block: what GitHub's margins come to, collapsed between blocks.
fn spacing(blocks: &[DocBlock], index: usize) -> (f32, f32) {
    let above = |kind: &Kind| -> f32 {
        match kind {
            Kind::Heading { level: 1 | 2, .. } => 26.,
            Kind::Heading { .. } => 20.,
            Kind::Rule => 10.,
            _ => 0.,
        }
    };
    let below = |kind: &Kind, next: Option<&Kind>| -> f32 {
        match (kind, next) {
            (Kind::Item { .. }, Some(Kind::Item { .. })) => 4.,
            (Kind::Heading { .. }, _) => 12.,
            (Kind::Rule, _) => 18.,
            _ => 14.,
        }
    };
    let kind = &blocks[index].kind;
    let top = if index == 0 {
        INSET_TOP
    } else {
        let previous = below(&blocks[index - 1].kind, Some(kind));
        (above(kind) - previous).max(0.)
    };
    let bottom = if index + 1 == blocks.len() {
        INSET_BOTTOM
    } else {
        below(kind, blocks.get(index + 1).map(|block| &block.kind))
    };
    (top, bottom)
}

/// One item of the preview's list: a block in the column.
pub(in crate::editor::ui::markdown_preview) fn render_item(
    ctx: &Rc<Ctx>,
    index: usize,
    cx: &mut App,
) -> AnyElement {
    let Some(block) = ctx.doc.blocks.get(index) else {
        return div().into_any_element();
    };
    let theme = Theme::get(cx);
    let (top, bottom) = spacing(&ctx.doc.blocks, index);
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
                .pt(px(top))
                .pb(px(bottom))
                .child(render_block(block, 0, ctx, theme)),
        )
        .into_any_element()
}

/// A block (a quote's blocks too); `id` — the base of its elements' ids, unique within the list
/// item (the item has an id of its own).
fn render_block(block: &DocBlock, id: u64, ctx: &Rc<Ctx>, theme: &Theme) -> AnyElement {
    let ui = theme.ui;
    let centered = block.centered;
    let text = |spans: &[Span], color: Hsla, weight: FontWeight, n: u64| {
        doc_text(element_id(id + n), spans, color, weight, ctx, ui)
    };
    let element = match &block.kind {
        Kind::Heading { level, spans, .. } => {
            let (size, line) = match level {
                1 => (27., 36.),
                2 => (21., 30.),
                3 => (17., 25.),
                4 => (15., 22.),
                _ => (TEXT_SIZE, 21.),
            };
            let color = if *level >= 6 {
                ui.text_muted
            } else {
                ui.foreground
            };
            div()
                .text_size(px(size))
                .line_height(px(line))
                .when(*level <= 2, |heading| {
                    heading.pb(px(7.)).border_b_1().border_color(ui.divider)
                })
                .child(text(spans, color, FontWeight::SEMIBOLD, 0))
                .into_any_element()
        }
        Kind::Paragraph(spans) => div()
            .child(text(spans, ui.foreground, FontWeight::NORMAL, 0))
            .into_any_element(),
        Kind::Item {
            depth,
            marker,
            spans,
        } => {
            let marker = match marker {
                Marker::Bullet => div()
                    .w(px(16.))
                    .flex_none()
                    .text_color(ui.dim)
                    .child(match depth % 3 {
                        0 => "•",
                        1 => "◦",
                        _ => "▪",
                    })
                    .into_any_element(),
                Marker::Number(number) => div()
                    .min_w(px(20.))
                    .flex_none()
                    .text_color(ui.text_muted)
                    .child(number.clone())
                    .into_any_element(),
                Marker::Task(checked) => {
                    let line = block.lines.start;
                    let editor = ctx.editor.clone();
                    div()
                        .w(px(22.))
                        .h(px(TEXT_LINE))
                        .flex_none()
                        .flex()
                        .items_center()
                        .child(
                            ui::checkbox(element_id(id + 900), CheckState::from_bool(*checked), ui)
                                .on_click(move |_, _, cx| {
                                    if let Some(editor) = editor.upgrade() {
                                        editor
                                            .update(cx, |editor, cx| toggle_task(editor, line, cx));
                                    }
                                }),
                        )
                        .into_any_element()
                }
            };
            let done = matches!(marker_of(block), Some(Marker::Task(true)));
            div()
                .flex()
                .gap(px(6.))
                .pl(px(*depth as f32 * LIST_INDENT))
                .child(marker)
                .child(div().flex_1().min_w_0().child(text(
                    spans,
                    if done { ui.text_muted } else { ui.foreground },
                    FontWeight::NORMAL,
                    0,
                )))
                .into_any_element()
        }
        Kind::Quote(blocks) => div()
            .pl(px(14.))
            .border_l_2()
            .border_color(UiColors::tint(ui.foreground, 0.16))
            .text_color(ui.text_muted)
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(
                blocks
                    .iter()
                    .enumerate()
                    .map(|(n, inner)| render_block(inner, nested_id(id, n), ctx, theme)),
            )
            .into_any_element(),
        Kind::Alert { kind, blocks } => {
            let color = kind.color(&ui);
            div()
                .pl(px(14.))
                .py(px(2.))
                .border_l_2()
                .border_color(color)
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_color(color)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(icon(kind.icon(), color).size(px(15.)))
                        .child(kind.title()),
                )
                .children(
                    blocks
                        .iter()
                        .enumerate()
                        .map(|(n, inner)| render_block(inner, nested_id(id, n), ctx, theme)),
                )
                .into_any_element()
        }
        Kind::Code(code) => {
            markdown::chat_code_block(code, theme, element_id(id + 1000), None, None)
        }
        Kind::Table(table) => render_table(table, id, ctx, ui),
        Kind::Rule => div().h(px(1.)).bg(ui.divider).into_any_element(),
        Kind::Images(images) => render_images(images, centered, id, ctx, ui),
    };
    // Centered text keeps its block's width (a heading's rule runs across the column); a row of
    // pictures centers itself.
    if centered {
        div()
            .w_full()
            .text_center()
            .child(element)
            .into_any_element()
    } else {
        element
    }
}

fn marker_of(block: &DocBlock) -> Option<&Marker> {
    match &block.kind {
        Kind::Item { marker, .. } => Some(marker),
        _ => None,
    }
}

pub(in crate::editor::ui::markdown_preview) fn element_id(n: u64) -> ElementId {
    ElementId::NamedInteger("markdown".into(), n)
}

/// The id base of the `n`-th block inside a quote whose base is `id`: a range of its own.
fn nested_id(id: u64, n: usize) -> u64 {
    id + ((n as u64 + 1) << 20)
}

/// Text whose links click: web links open in the browser, files in Flux, anchors scroll the
/// preview, plugins' links go to their plugins.
fn doc_text(
    id: ElementId,
    spans: &[Span],
    color: Hsla,
    weight: FontWeight,
    ctx: &Rc<Ctx>,
    ui: UiColors,
) -> AnyElement {
    let (text, runs) = markdown::styled_parts(spans, color, ui, weight, false, None);
    let mut targets: Vec<(Range<usize>, Target)> = Vec::new();
    let mut code = Vec::new();
    let mut start = 0;
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let range = start..start + span.text.len();
        start = range.end;
        if let Some(target) = &span.target {
            if let Some(destination) = resolve(target, ctx.dir.as_deref()) {
                targets.push((range, Target::Go(destination)));
            }
        } else if span.style.code || span.style.link || span.style.kbd {
            code.push(range);
        } else {
            for found in links::web_links(&span.text) {
                let url = span.text[found.clone()].to_string();
                targets.push((
                    range.start + found.start..range.start + found.end,
                    Target::Go(Destination::Web(url)),
                ));
            }
        }
    }
    let taken: Vec<Range<usize>> = targets
        .iter()
        .map(|(range, _)| range.clone())
        .chain(code)
        .collect();
    targets.extend(links::plugin_targets(&text, &taken).into_iter().filter_map(
        |(range, target)| match target {
            links::Target::Plugin(link) => Some((range, Target::Plugin(link))),
            links::Target::Url(_) => None,
        },
    ));
    targets.sort_by_key(|(range, _)| range.start);
    let text = SharedString::from(text);
    if targets.is_empty() {
        return StyledText::new(text).with_runs(runs).into_any_element();
    }
    let ranges: Vec<Range<usize>> = targets.iter().map(|(range, _)| range.clone()).collect();
    let runs = links::link_runs(runs, &ranges, ui.accent_text);
    let targets = Rc::new(targets);
    let clicked = targets.clone();
    let ctx = ctx.clone();
    InteractiveText::new(id, StyledText::new(text).with_runs(runs))
        .on_click(ranges, move |index, window, cx| match clicked.get(index) {
            Some((_, Target::Go(destination))) => ctx.follow(destination, window, cx),
            Some((_, Target::Plugin(link))) => {
                let store = links::store_of(window, cx);
                links::activate(link, store, cx);
            }
            None => {}
        })
        .tooltip(move |index, window, cx| {
            let (_, target) = targets.iter().find(|(range, _)| range.contains(&index))?;
            match target {
                Target::Go(Destination::Web(url)) => Some(links::url_tooltip(url, cx)),
                Target::Go(Destination::File(path, _)) => {
                    Some(links::url_tooltip(&path.to_string_lossy(), cx))
                }
                Target::Go(Destination::Anchor(_)) => None,
                Target::Plugin(link) => {
                    let store = links::store_of(window, cx);
                    links::tooltip_view(link, store, cx)
                }
            }
        })
        .into_any_element()
}

/// A table: the header on a tinted background, rows between thin lines.
fn render_table(table: &Table, id: u64, ctx: &Rc<Ctx>, ui: UiColors) -> AnyElement {
    let columns = table.align.len().max(1) as u64;
    let fits = markdown::column_fits(table);
    let header_empty = table
        .header
        .iter()
        .all(|cell| cell.iter().all(|span| span.text.trim().is_empty()));
    let row = |row_index: u64, cells: &[Vec<Span>], header: bool| {
        div()
            .flex()
            .when(header, |row| row.bg(UiColors::tint(ui.foreground, 0.05)))
            .children(cells.iter().enumerate().map(|(column, spans)| {
                let align = table.align.get(column).copied().unwrap_or_default();
                let weight = if header {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                };
                let n = 1 + row_index * columns + column as u64;
                // A block, not a flex row: the text takes the cell's width and wraps in it.
                let fit = fits.get(column).copied().unwrap_or_default();
                fit.sized(div(), TEXT_SIZE * 0.6, 21.)
                    .px(px(10.))
                    .py(px(6.))
                    .when(column > 0, |cell| {
                        cell.border_l_1().border_color(ui.divider)
                    })
                    .map(|cell| match align {
                        Align::Left => cell.text_left(),
                        Align::Center => cell.text_center(),
                        Align::Right => cell.text_right(),
                    })
                    .child(doc_text(
                        element_id(id + n),
                        spans,
                        ui.foreground,
                        weight,
                        ctx,
                        ui,
                    ))
            }))
    };
    let body = div()
        .flex()
        .flex_col()
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.divider)
        .overflow_hidden()
        // A header of empty cells (`| | |`, a table of two columns without titles) isn't drawn.
        .when(!header_empty, |table_box| {
            table_box.child(row(0, &table.header, true))
        })
        .children(table.rows.iter().enumerate().map(|(index, cells)| {
            row(index as u64 + 1, cells, false).when(index > 0 || !header_empty, |row| {
                row.border_t_1().border_color(ui.divider)
            })
        }));
    // The cells take the block's ids from 1 on: the frame's is far past them, in the block's range.
    markdown::table_frame(
        element_id(id + (1 << 19)),
        &fits,
        TEXT_SIZE * 0.6,
        21.,
        body,
    )
}
