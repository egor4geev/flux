//! Settings → Agents → one agent: the country check.

use gpui::prelude::*;
use gpui::{Context, Div, div, px};

use crate::agents::region_status;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::region_guard::{self, Verdict};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::settings_view::SettingsView;
use crate::i18n::{tr, trf};

impl SettingsView {
    /// Country Check: blocked countries input and chips for `agent_id`.
    pub(super) fn render_countries_for(
        &self,
        agent_id: &str,
        agent_name: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let text = self.countries.read(cx).text();
        let invalid = flux_agent::region::invalid_codes(&text);
        let codes = settings::agent_config(agent_id, cx).blocked_countries;
        let chips = codes.iter().map(|code| {
            let name = region_guard::country_name(code);
            div()
                .flex_none()
                .h(px(26.))
                .pl(px(8.))
                .pr(px(10.))
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(13.))
                .bg(ui.input_background)
                .border_1()
                .border_color(ui.input_border)
                .text_size(px(theme::TEXT_SM))
                .child(region_status::flag(code, 14.))
                .child(
                    div()
                        .text_color(ui.foreground)
                        .child(name.clone().unwrap_or_else(|| code.clone())),
                )
                .when(name.is_some(), |chip| {
                    chip.child(div().text_color(ui.dim).child(code.clone()))
                })
        });
        let note = codes.is_empty().then(|| {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(trf(
                    "No countries on the list: {0} is blocked only when the country can't be found out.",
                    &[&agent_name],
                ))
        });
        let typos = (!invalid.is_empty()).then(|| {
            div()
                .flex()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(
                    div()
                        .flex_none()
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .child(icon(IconName::Warning, ui.warning).size(px(13.))),
                )
                .child(div().flex_1().min_w_0().child(trf(
                    "Not country codes: {0}. The list stays as it was until they are fixed.",
                    &[&invalid.join(", ")],
                )))
        });
        div()
            .px_3()
            .pt_1()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_color(ui.text_muted)
                    .child(tr("Blocked countries")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(self.countries.clone())
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(tr(
                                "Two-letter country codes, separated by commas: RU, BY, IR.",
                            )),
                    ),
            )
            .when(!codes.is_empty(), |list| {
                list.child(div().pt_0p5().flex().flex_wrap().gap_1p5().children(chips))
            })
            .children(note)
            .children(typos)
            .with_transition(
                "countries-dim",
                if on { 1. } else { 0.6 },
                motion::FADE,
                |list, opacity| list.opacity(opacity),
            )
    }

    /// Country Check status box for a specific `agent_id`.
    pub(super) fn render_region_now_for(&self, agent_id: &str, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let verdict = region_guard::verdict_for(agent_id, cx);
        let agent_name = crate::base::agent_registry::descriptor(agent_id, cx)
            .map(|desc| desc.name)
            .unwrap_or_else(|| agent_id.to_string());
        let asking = region_guard::global(cx).is_some_and(|guard| guard.read(cx).is_checking());
        let place = match &verdict {
            Verdict::Off => tr("Not checked").to_string(),
            Verdict::Checking => tr("Checking the country of the IP address…").to_string(),
            Verdict::Unknown(_) => tr("The country of the IP address is unknown").to_string(),
            verdict => region_status::place(verdict).unwrap_or_default(),
        };
        let checked = match (region_status::checked(&verdict), asking) {
            (_, true) if verdict != Verdict::Checking => Some(tr("checking now…").to_string()),
            (Some(_), _) => verdict
                .checked_at()
                .map(|at| trf("checked {0}", &[&region_status::ago(at)])),
            (None, _) => None,
        };
        let mark =
            region_status::mark(&verdict, 20., "settings-region-pulse", ui).unwrap_or_else(|| {
                icon(IconName::Globe, ui.dim)
                    .size(px(18.))
                    .into_any_element()
            });
        div()
            .mx_3()
            .mt_1()
            .mb_1p5()
            .px_3()
            .py(px(10.))
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .border_color(if verdict.blocks() {
                UiColors::tint(ui.error, 0.4)
            } else {
                ui.input_border
            })
            .child(
                div()
                    .flex_none()
                    .w(px(24.))
                    .flex()
                    .justify_center()
                    .child(mark),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().text_color(ui.foreground).child(place))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x_1()
                            .text_size(px(theme::TEXT_SM))
                            .child(
                                div()
                                    .text_color(region_status::tone(&verdict, ui))
                                    .child(region_status::state(&verdict, &agent_name)),
                            )
                            .children(checked.map(|checked| {
                                div().text_color(ui.dim).child(format!("· {checked}"))
                            })),
                    ),
            )
            .when(verdict != Verdict::Off, |row| {
                row.child(
                    ui::available(
                        ui::text_button(
                            "claude-country-check-again",
                            if asking {
                                tr("Checking…")
                            } else {
                                tr("Check Again")
                            },
                            false,
                            ui,
                        ),
                        !asking,
                    )
                    .when(!asking, |button| {
                        button.on_click(cx.listener(|_, _, _, cx| {
                            region_guard::check_again(cx);
                            cx.notify();
                        }))
                    }),
                )
            })
    }
}
