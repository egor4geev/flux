use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::welcome::ui::guide::{WelcomeGuide, heading};
use crate::welcome::ui::shortcuts::{Group, groups, palette_picture};

/// The column of a row's keys: the widest (⇧⌘F, ⌘Esc) fit, the labels start on one line.
const KEYS_WIDTH: f32 = 62.;

const ROW_HEIGHT: f32 = 30.;

/// The gap between the keys and the label.
const KEYS_GAP: f32 = 10.;

pub fn render(
    _guide: &mut WelcomeGuide,
    _window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let palette = ui::shortcut_for(&crate::search::command_palette::Toggle, cx)
        .map(|keys| keys.to_string())
        .unwrap_or_default();
    let lead = trf(
        "Everything else is in the command palette ({0}): every command there shows its keys. This page opens again from Help → Keyboard Shortcuts.",
        &[&palette],
    );
    let groups = div()
        .mt(px(26.))
        .flex()
        .flex_wrap()
        .gap_x(px(16.))
        .gap_y(px(18.))
        .children(
            groups()
                .into_iter()
                .map(|group| render_group(group, ui, cx)),
        );
    div()
        .id("welcome-shortcuts")
        .size_full()
        .overflow_y_scroll()
        .px(px(36.))
        .pt(px(28.))
        .pb(px(24.))
        .flex()
        .flex_col()
        .child(heading(
            tr("Tour · Keys"),
            tr("Keys Worth Remembering"),
            lead,
            ui,
        ))
        .child(groups)
        .child(div().flex_1().min_h(px(24.)))
        .child(div().flex().justify_center().child(palette_picture(ui, cx)))
        .into_any_element()
}

/// A group: its title over the labels, then a row per command that has keys — the keys right
/// aligned in their column, the command's name.
fn render_group(group: Group, ui: UiColors, cx: &App) -> Div {
    let rows = group.keys.into_iter().filter_map(|(action, label)| {
        let keys = ui::shortcut_for(action.as_ref(), cx)?;
        Some(
            div()
                .h(px(ROW_HEIGHT))
                .flex()
                .items_center()
                .gap(px(KEYS_GAP))
                .child(
                    div()
                        .w(px(KEYS_WIDTH))
                        .flex_none()
                        .flex()
                        .justify_end()
                        .child(ui::keys(&keys, ui)),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(theme::TEXT_MD))
                        .whitespace_nowrap()
                        .child(tr(label)),
                ),
        )
    });
    div()
        .w(px(group.width))
        .flex()
        .flex_col()
        .child(
            div()
                .pl(px(KEYS_WIDTH + KEYS_GAP))
                .pb(px(6.))
                .child(ui::section_label(tr(group.title), ui)),
        )
        .children(rows)
}
