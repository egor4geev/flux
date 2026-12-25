use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::welcome::ui::guide::{WelcomeGuide, heading, key_row};
use crate::welcome::ui::shortcuts::{Group, groups};

pub fn render(cx: &mut Context<WelcomeGuide>) -> AnyElement {
    let ui = Theme::ui(cx);
    let palette = ui::shortcut_for(&crate::search::command_palette::Toggle, cx).unwrap_or_default();
    let lead = trf(
        "The rest is in the command palette, {0}. This page opens again from Help → Keyboard Shortcuts.",
        &[&palette],
    );
    let groups: Vec<Div> = groups()
        .into_iter()
        .map(|group| render_group(group, ui, cx))
        .collect();
    div()
        .child(heading(tr("Keys Worth Remembering"), lead, ui))
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_x(px(34.))
                .gap_y(px(14.))
                .children(groups),
        )
        .into_any_element()
}

/// A group: its title, then a row per command that has keys.
fn render_group(group: Group, ui: UiColors, cx: &App) -> Div {
    let rows = group.keys.into_iter().filter_map(|(action, label)| {
        let keys = ui::shortcut_for(action.as_ref(), cx)?;
        Some(key_row(tr(label), &keys, ui))
    });
    div()
        .min_w_0()
        .child(
            div()
                .pb(px(6.))
                .border_b_1()
                .border_color(ui.divider)
                .child(ui::section_label(tr(group.title), ui).text_size(px(theme::TEXT_SM))),
        )
        .children(rows)
}
