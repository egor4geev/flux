//! Settings → Agents → one agent: one page for every agent, drawn from what is known of it.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, SharedString, Window, div};

use crate::agents::CliState;
use crate::base::params::{Extra, Param, ParamList, column};
use crate::base::theme::Theme;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::implementations::agent_country::{countries, place_now};
use crate::frame::ui::settings_view::implementations::agent_hero::{hero, state_card, way_back};
use crate::frame::ui::settings_view::implementations::agent_params::{agent_params, param_id};
use crate::frame::ui::settings_view::implementations::agent_parts::{
    abilities, connection, limits, loading,
};
use crate::frame::ui::settings_view::{AgentFacts, SettingsView};
use crate::i18n::{tr, trf};

/// A window narrower than this has one column of what an agent can do, and names above commands.
pub(super) const NARROW: f32 = 760.;

impl SettingsView {
    /// The parameters of the agent `id`.
    pub(super) fn params_of(&self, id: &str, cx: &App) -> Vec<Param> {
        let Some(facts) = self.agent(id, cx) else {
            return Vec::new();
        };
        let workspace = self.workspace.clone();
        let own_proxy = move |agent: Option<&str>, cx: &mut App| {
            let view = workspace
                .read_with(cx, |workspace, _| workspace.modal_view::<Self>())
                .ok()
                .flatten();
            if let Some(view) = view {
                view.update(cx, |view, cx| {
                    view.custom_proxy_for = agent.map(str::to_string);
                    cx.notify();
                });
            }
        };
        agent_params(&facts, &self.claude.downgrade(), Rc::new(own_proxy))
    }

    pub(super) fn agent_param(&self, id: &str, key: &str, cx: &App) -> Option<Param> {
        let wanted = param_id(id, key);
        self.params_of(id, cx)
            .into_iter()
            .find(|param| param.id == wanted)
    }

    /// Turns the agent on or off.
    pub(super) fn turn_agent(
        &mut self,
        id: &str,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(param) = self.agent_param(id, "enabled", cx) {
            param.set(&on.into(), window, cx);
        }
        cx.notify();
    }

    pub(super) fn render_agent(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(facts) = self.agent(id, cx) else {
            return div().child(tr("Agent not found")).into_any_element();
        };
        let ui = Theme::ui(cx);
        let mut params = self.params_of(id, cx);
        let changed = params.iter().any(Param::changed);
        let mut take = |key: &str| {
            let id = param_id(id, key);
            let at = params.iter().position(|param| param.id == id)?;
            Some(params.remove(at))
        };
        // The switch is in the agent's own line.
        take("enabled");
        let path = take("path");
        let waiting = is_loading(&facts);
        if waiting {
            let _ = [take("model"), take("effort"), take("mode")];
        }
        let list = |params: Vec<Param>, cx: &mut Context<Self>| {
            let countries_id = param_id(id, "blocked_countries");
            ParamList::new(params)
                .wide(param_id(id, "extra_args"))
                .after(
                    countries_id.clone(),
                    countries(&facts, ui).into_any_element(),
                )
                .after(countries_id, place_now(&facts, cx))
        };
        let state = state_card(&facts, window, cx);
        let narrow = window.viewport_size().width < gpui::px(NARROW);
        column()
            .child(
                div()
                    .child(way_back(&facts, changed, cx))
                    .child(hero(&facts, cx))
                    .children(state),
            )
            .child(connection(&facts, path, cx))
            .children(limits(&facts, ui))
            .children(waiting.then(|| loading(ui)))
            .child(list(params, cx))
            .child(abilities(&facts, narrow, ui))
            .into_any_element()
    }
}

/// Nothing is known of the agent's models yet, and it is being asked.
fn is_loading(facts: &AgentFacts) -> bool {
    facts.runtime.cli == CliState::Checking && facts.runtime.models.is_empty()
}

/// What the search finds on an agent's page besides its parameters. No account is named: only the page
/// itself shows it.
pub(super) fn extras(view: &SettingsView, section: &Section, cx: &App) -> Vec<Extra> {
    let Section::Agent(id) = section else {
        return Vec::new();
    };
    let Some(facts) = view.agent(id, cx) else {
        return Vec::new();
    };
    let agent = facts.agent();
    let names: SharedString = format!("{} {}", agent.full_name, agent.cli_label).into();
    let extra = |key: &str, label: &str, hint: String, words: &str| {
        Extra::new(format!("{key}-{id}"), label.to_string())
            .hint(hint)
            .words(format!("{names} {words}"))
    };
    let mut extras = vec![extra(
        "account",
        tr("Account and sign-in"),
        trf("Who is signed in to {0}, and its program", &[&agent.name]),
        tr("log in out login subscription plan"),
    )];
    if facts.signed_in() {
        extras.push(extra(
            "limits",
            tr("Subscription limits"),
            tr("5 hours and a week").to_string(),
            tr("usage left quota"),
        ));
    }
    extras.push(extra(
        "country",
        tr("Country of the IP address"),
        trf(
            "Where the network is now, and whether {0} may work",
            &[&agent.name],
        ),
        tr("region geolocation vpn"),
    ));
    extras
}
