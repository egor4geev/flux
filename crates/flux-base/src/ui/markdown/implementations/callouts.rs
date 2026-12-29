//! Drawing callout cards (`> [!note]`, `> [!tip]`, `> [!important]`, `> [!warning]`,
//! `> [!caution]`).

use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, Hsla, SharedString, div, px};

use crate::components::RADIUS_MD;
use crate::icons;
use crate::model::markdown::{Block, CalloutKind, Span};
use crate::selection::{Collect, Joint};
use crate::theme::Theme;
use crate::ui::markdown::{Marks, TextIds, clickable, render_blocks_on, styled_parts_on};

#[allow(clippy::too_many_arguments)]
pub(in crate::ui::markdown) fn render_callout(
    kind: CalloutKind,
    title: &[Span],
    blocks: &[Block],
    color: Hsla,
    theme: &Theme,
    copy: Option<&SharedString>,
    marks: Option<&Marks>,
    select: Option<&Collect>,
    texts: &TextIds,
    index: usize,
) -> AnyElement {
    let ui = theme.ui;
    let chat = copy.is_some();
    let role = kind.color();
    let card_bg = role.callout_background(ui);
    let accent = role.resolve(ui, card_bg);
    let border = role.callout_border(ui);

    let title_element = if title.is_empty() {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(kind.default_title())
            .into_any_element()
    } else {
        let (text, runs) =
            styled_parts_on(title, color, ui, card_bg, FontWeight::SEMIBOLD, chat, marks);
        let select = select.map(|select| (select, Joint::Block, None));
        clickable(texts.id(index, 0), text, runs, title, ui, select)
    };

    let nested_copy = copy.map(|prefix| SharedString::from(format!("{prefix}-c{index}")));
    let nested_ids = texts.nested(index);

    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap(px(10.))
        .pt(px(10.))
        .pb(px(11.))
        .pl(px(12.))
        .pr(px(14.))
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(border)
        .bg(card_bg)
        .child(
            div()
                .flex_none()
                .mt(px(3.))
                .child(icons::icon(kind.icon(), accent).size(px(15.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(title_element)
                .when(!blocks.is_empty(), |col| {
                    col.child(render_blocks_on(
                        blocks,
                        color,
                        theme,
                        card_bg,
                        nested_copy,
                        marks,
                        select,
                        &nested_ids,
                    ))
                }),
        )
        .into_any_element()
}
