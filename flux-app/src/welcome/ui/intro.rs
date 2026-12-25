//! The first slide: a sentence about Flux, three of its ways of working with their keys, and two
//! choices that apply at once — the language of the interface, so the rest of the guide reads in it,
//! and the landscape over every slide. Both are the parameters of Settings.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, SharedString, div, px};

use super::guide::{WelcomeGuide, centered_heading, key_cap};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{Control, Param, ParamControl};
use crate::base::theme::{Theme, UiColors};
use crate::frame::settings_look::landscape_param;
use crate::frame::settings_view::language_param;
use crate::i18n::tr;

pub fn render(cx: &mut Context<WelcomeGuide>) -> AnyElement {
    let ui = Theme::ui(cx);
    // The ways of working, with the keys the keymap really has.
    let ways = [
        (
            ui::shortcut_for(&crate::search::file_finder::Toggle, cx),
            tr("Everything from the keyboard"),
        ),
        (
            ui::shortcut_for(&crate::git::Commit, cx),
            tr("Version control in windows"),
        ),
        (
            ui::shortcut_for(&crate::agents::ToggleClaude, cx),
            tr("AI agents inside"),
        ),
    ];
    let language = div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(IconName::Globe, ui.text_muted).size(px(15.)))
        .child(ParamControl::new(language_param(cx)));
    div()
        .w_full()
        .pt(px(8.))
        .flex()
        .flex_col()
        .items_center()
        .child(centered_heading(
            tr("Welcome to Flux"),
            tr(
                "A fast native code editor for macOS — with code understanding, version control and AI coding agents built in.",
            ),
            ui,
        ))
        .child(
            div()
                .mt(px(14.))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap_x(px(20.))
                .gap_y_2()
                .children(ways.into_iter().map(|(keys, label)| way(keys, label, ui))),
        )
        .child(
            div()
                .mt(px(22.))
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap_x(px(14.))
                .gap_y(px(10.))
                .child(language)
                .children(landscape(cx).map(ParamControl::new)),
        )
        .into_any_element()
}

/// A way of working: its keys and a few words.
fn way(keys: Option<SharedString>, label: &'static str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_color(ui.text_soft)
        .children(keys.map(|keys| key_cap(&keys, ui)))
        .child(label)
}

/// The scene as a menu: a palette before the chosen one's name says what it is.
fn landscape(cx: &App) -> Option<Param> {
    let mut param = landscape_param(cx)?;
    let mut choices = param.control.choices().to_vec();
    for choice in &mut choices {
        choice.icon = Some(IconName::Palette);
    }
    param.control = Control::Select(choices);
    Some(param)
}
