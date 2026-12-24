//! Settings → Agents: the page of all agents, and a page for each of them.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, div};

use crate::base::agent_registry;
use crate::base::icons::IconName;
use crate::base::params::{Param, ParamList, ParamRow, Section as Part, card, column};
use crate::base::settings;
use crate::base::theme::Theme;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::implementations::agent_detail::extras;
use crate::frame::ui::settings_view::implementations::agent_rows::{agent_row, none_enabled};
use crate::frame::ui::settings_view::implementations::agent_source::in_order;
use crate::frame::ui::settings_view::implementations::shared_params::{
    DEFAULT_AGENT, default_param, shared_params,
};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_agents(cx));
    let icon = PageIcon::Named(IconName::Agents);
    Page::new(Section::Agents, Group::Agents, tr("All Agents"), icon, body)
        .lead(tr("Connected agents and shared rules."))
        .params(|view, _, cx| view.shared_agent_params(cx))
}

/// A page per agent Flux knows.
pub(super) fn agent_pages(cx: &App) -> Vec<Page> {
    let body = Body::Drawn(|view, section, window, cx| match section {
        Section::Agent(id) => view.render_agent(id, window, cx),
        _ => div().into_any_element(),
    });
    in_order(cx)
        .iter()
        .map(|factory| {
            let agent = factory.descriptor().clone();
            let section = Section::Agent(agent.id.as_str().to_string().into());
            let name = agent.name.clone();
            let icon = PageIcon::Agent(Box::new(agent));
            Page::new(section, Group::Agents, name, icon, body)
                .params(|view, section, cx| match section {
                    Section::Agent(id) => view.params_of(id, cx),
                    _ => Vec::new(),
                })
                .extras(extras)
        })
        .collect()
}

impl SettingsView {
    /// What belongs to no agent alone: the default one first.
    fn shared_agent_params(&self, cx: &App) -> Vec<Param> {
        // Out of the box, the first of those that are on.
        let on = agent_registry::enabled_factories(cx);
        let first = on.first().map(|factory| factory.descriptor().id.as_str());
        let default = default_param(
            &self.all_agents(cx),
            first.unwrap_or_default(),
            self.claude.downgrade(),
        );
        let shared = shared_params(&settings::agents(cx), &self.claude);
        default.into_iter().chain(shared).collect()
    }

    fn render_agents(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let mut params = self.shared_agent_params(cx);
        let default = params.iter().position(|param| param.id == DEFAULT_AGENT);
        let default = match default {
            Some(at) => ParamRow::new(params.remove(at)).into_any_element(),
            None => none_enabled(ui),
        };
        let agents = self.all_agents(cx);
        let mut rows: Vec<AnyElement> = agents.iter().map(|facts| agent_row(facts, cx)).collect();
        rows.push(default);
        column()
            .child(Part::new(tr("Connected Agents")).child(card(rows, ui)))
            .child(ParamList::new(params))
            .into_any_element()
    }
}
