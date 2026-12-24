//! Settings → Agents → one agent: the countries it is stopped in and where the network is now.

use gpui::prelude::*;
use gpui::{Context, Div, div, px};

use crate::agents::region_status;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::Line;
use crate::base::region_guard::{self, Verdict};
use crate::base::theme::{Theme, UiColors};
use crate::frame::ui::settings_view::implementations::agent_hero::country_again;
use crate::frame::ui::settings_view::{AgentFacts, SettingsView};
use crate::i18n::{tr, trf};

/// The countries of the list by their names, or what an empty list means.
pub(super) fn countries(facts: &AgentFacts, ui: UiColors) -> Div {
    let codes = &facts.config.blocked_countries;
    let row = div()
        .w_full()
        .px(px(14.))
        .py(px(9.))
        .flex()
        .flex_wrap()
        .gap(px(6.));
    if codes.is_empty() {
        return row.child(div().w_full().text_color(ui.warning).child(trf(
            "No countries on the list: {0} is blocked only when the country can't be found out.",
            &[&facts.agent().name],
        )));
    }
    row.children(codes.iter().map(|code| {
        let name = region_guard::country_name(code);
        ui::tag("", ui)
            .h(px(22.))
            .child(div().mr(px(6.)).child(region_status::flag(code, 12.)))
            .child(name.unwrap_or_else(|| code.clone()))
    }))
}

/// Where the network sees this computer now, and what that means for the agent.
pub(super) fn place_now(facts: &AgentFacts, cx: &mut Context<SettingsView>) -> Line {
    let ui = Theme::ui(cx);
    let verdict = &facts.verdict;
    let name = &facts.agent().name;
    let place = match verdict {
        Verdict::Off => tr("Not checked").to_string(),
        Verdict::Checking => tr("Checking the country of the IP address…").to_string(),
        Verdict::Unknown(_) => tr("The country of the IP address is unknown").to_string(),
        verdict => region_status::place(verdict).unwrap_or_default(),
    };
    let checked = match verdict.checked_at() {
        _ if *verdict == Verdict::Checking => None,
        _ if facts.asking_country => Some(tr("checking now…").to_string()),
        at => at.map(|at| trf("checked {0}", &[&region_status::ago(at)])),
    };
    let globe = || {
        icon(IconName::Globe, ui.text_muted)
            .size(px(16.))
            .into_any_element()
    };
    let mark = region_status::mark(verdict, 16., "settings-region-pulse", ui);
    let state = div()
        .flex()
        .flex_wrap()
        .gap_x(px(4.))
        .child(
            div()
                .text_color(region_status::tone(verdict, ui))
                .child(region_status::state(verdict, name)),
        )
        .children(checked.map(|checked| format!("· {checked}")));
    let line = Line::new(place)
        .hint(state)
        .icon(mark.unwrap_or_else(globe))
        .place(format!("country-{}", facts.id()));
    if *verdict == Verdict::Off {
        line
    } else {
        line.control(country_again(facts, cx))
    }
}
