use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, Div, FontWeight, SharedString, div, img, linear_color_stop,
    linear_gradient, point, px,
};

use crate::base::settings::{self, SubagentWorktree};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, icons};
use crate::frame::ui::settings_view::SettingsView;
use crate::i18n::tr;

/// The logo on a tile like the app icon: dark glass, a highlight, the colored spark, and a soft
/// accent glow.
pub(in crate::frame::ui::settings_view) fn logo_tile(size: f32, ui: UiColors) -> Div {
    let radius = size * 0.25;
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(linear_gradient(
            180.,
            linear_color_stop(ui.elevated, 0.),
            linear_color_stop(UiColors::tint(ui.island, 1.), 1.),
        ))
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(vec![
            BoxShadow {
                color: UiColors::tint(ui.accent, 0.30),
                offset: point(px(0.), px(size * 0.13)),
                blur_radius: px(size * 0.42),
                spread_radius: px(-6.),
            },
            BoxShadow {
                color: UiColors::tint(ui.shadow, 0.3),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
            },
        ])
        .child(ui::sheen(ui, radius))
        .child(img(icons::LOGO).size(px(size * 0.68)))
}

/// A section's title and its description.
pub(in crate::frame::ui::settings_view) fn section_header(
    title: &'static str,
    description: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_color(ui.text_muted).child(description.into()))
}

/// A value in About: plain text that can be selected by eye, not edited.
pub(in crate::frame::ui::settings_view) fn plain(
    text: impl Into<SharedString>,
    ui: UiColors,
) -> AnyElement {
    div()
        .text_color(ui.foreground)
        .child(text.into())
        .into_any_element()
}

/// Shared policy for isolated worktrees, regardless of the agent that created them.
pub(in crate::frame::ui::settings_view) fn worktree_row(
    agents: &settings::AgentsSettings,
    cx: &mut Context<SettingsView>,
) -> Div {
    let ui = Theme::ui(cx);
    let options = [
        (SubagentWorktree::Ask, tr("Ask")),
        (SubagentWorktree::Keep, tr("Always keep")),
        (SubagentWorktree::Delete, tr("Always delete")),
    ];
    let choices = options
        .into_iter()
        .enumerate()
        .map(|(index, (choice, label))| {
            div()
                .id(("subagent-worktree", index))
                .flex()
                .items_center()
                .gap_1p5()
                .px_2()
                .py_1()
                .rounded(px(ui::RADIUS_MD))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .on_click(cx.listener(move |_, _, _, cx| {
                    settings::update_agents(cx, |agents| agents.subagent_worktree = choice);
                    cx.notify();
                }))
                .child(ui::radio(
                    ("subagent-worktree-radio", index),
                    agents.subagent_worktree == choice,
                    ui,
                ))
                .child(label)
        });
    div()
        .px_3()
        .py_2()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(tr("Worktree after a subagent finishes"))
        .child(div().flex().flex_wrap().gap_1().children(choices))
}
