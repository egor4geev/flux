//! What a project opens with (the guide's third slide): the agents — a chat in the middle and their
//! console on the left — or the files. The same parameters as in Settings → Panels, applied at once.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Stateful, div, px};

use super::guide::{WelcomeGuide, by_tab, heading};
use super::pictures::workspace;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::{Line, Param, ParamControl, card};
use crate::base::settings::{self, Density, FirstPanel};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::settings_look::opening_params;
use crate::i18n::tr;

const PICTURE: f32 = 142.;

/// The console's row while projects open with files.
const DIMMED: f32 = 0.65;

pub fn render(cx: &mut Context<WelcomeGuide>) -> AnyElement {
    let ui = Theme::ui(cx);
    let (first, console) = opening_params(cx);
    let agents_work = first.enabled;
    let agents_first = agents_work && first.value == FirstPanel::Agents.key();
    // With the agents turned off their card stays, dimmed: the hint of the parameter says why.
    let reason = (!agents_work).then(|| first.hint.clone());
    let cards = [FirstPanel::Agents, FirstPanel::Files].map(|panel| {
        let chosen = (panel == FirstPanel::Agents) == agents_first;
        choice(panel, chosen, &first, cx)
    });
    let line = if agents_first {
        Line::new(console.label.clone())
            .hint(console.hint.clone())
            .control(ParamControl::new(console))
    } else {
        let hint = reason.unwrap_or_else(|| {
            tr("The console opens by the button “Agents” on the strip with the tools.").into()
        });
        Line::new(console.label.clone()).hint(hint)
    };
    div()
        .flex()
        .flex_col()
        .child(heading(
            tr("What to Start With?"),
            tr(
                "Choose what opens when you enter a project. Files and chats always stay at hand, in tabs.",
            ),
            ui,
        ))
        .child(div().grid().grid_cols(2).gap(px(12.)).children(cards))
        .child(
            div()
                .mt(px(14.))
                .when(!agents_first, |row| row.opacity(DIMMED))
                .child(card([line.level()], ui).block()),
        )
        .into_any_element()
}

/// A way to begin: its small workspace, its name, what stands where.
fn choice(
    panel: FirstPanel,
    chosen: bool,
    param: &Param,
    cx: &mut Context<WelcomeGuide>,
) -> Stateful<Div> {
    let ui = Theme::ui(cx);
    let (name, detail) = match panel {
        FirstPanel::Agents => (
            tr("Agents"),
            tr("A chat in the middle, the console with chats and folders on the left"),
        ),
        FirstPanel::Files => (
            tr("Files"),
            tr("The project tree on the left, a file in the middle"),
        ),
    };
    let compact = settings::appearance(cx).density == Density::Compact;
    let picture = workspace(panel, settings::panels(cx).console, compact, PICTURE, cx);
    let available = param.enabled || chosen;
    let card = div()
        .id(panel.key())
        .min_w_0()
        .p(px(8.))
        .pb(px(12.))
        .rounded(px(ui::RADIUS_LG))
        .bg(ui.island)
        .border_1()
        .border_color(ui.island_border)
        .relative()
        .child(picture)
        .child(
            div()
                .mt(px(10.))
                .px(px(6.))
                .min_h(px(18.))
                .flex()
                .items_center()
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                .when(chosen, |row| {
                    row.child(icon(IconName::CheckCircle, ui.accent_text).size(px(16.)))
                }),
        )
        .child(
            div()
                .mt(px(3.))
                .px(px(6.))
                .text_size(px(theme::TEXT_SM))
                .line_height(px(17.))
                .text_color(ui.text_muted)
                .child(detail),
        )
        .when(chosen, |card| card.child(picked(ui)));
    if !available {
        return card.opacity(ui::UNAVAILABLE_OPACITY);
    }
    let param = param.clone();
    by_tab(card, ui)
        .cursor_pointer()
        .hover(move |card| card.bg(ui.hover))
        .on_click(move |_, window, cx| param.set(&panel.key().into(), window, cx))
}

/// The accent's frame over the chosen card.
fn picked(ui: UiColors) -> Div {
    div()
        .absolute()
        .inset(px(-1.))
        .rounded(px(ui::RADIUS_LG))
        .border_2()
        .border_color(ui.accent)
}
