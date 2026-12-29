use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, div, px};

use flux_base::markdown::{self, Block};
use flux_base::theme::{self, Theme, UiColors};

/// The agent's plan: its numbered steps with their numbers in circles, the rest as Markdown.
pub(crate) fn plan_steps(blocks: &[Block], color: Hsla, theme: &Theme) -> Div {
    let ui = theme.ui;
    let mut column = div().w_full().min_w_0().flex().flex_col().gap(px(8.));
    let mut plain = 0;
    for (index, block) in blocks.iter().enumerate() {
        let Block::Item {
            depth: 0,
            marker,
            checked: None,
            spans,
        } = block
        else {
            continue;
        };
        let Some(number) = marker.strip_suffix(['.', ')']) else {
            continue;
        };
        if plain < index {
            column = column.child(markdown::render(&blocks[plain..index], color, theme));
        }
        plain = index + 1;
        let text = [Block::Paragraph(spans.clone())];
        column = column.child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(step_number(number, ui))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(markdown::render(&text, color, theme)),
                ),
        );
    }
    if plain < blocks.len() {
        column = column.child(markdown::render(&blocks[plain..], color, theme));
    }
    column
}

fn step_number(number: &str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(20.))
        .min_w(px(20.))
        .px(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .bg(ui.pressed)
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.text_soft)
        .child(number.to_string())
}
