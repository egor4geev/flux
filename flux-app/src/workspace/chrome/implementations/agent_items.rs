//! The agents in the status bar: the session that works or waits, the limits of the subscription.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Corner, Div, Entity, MouseDownEvent, Stateful, div, point, px,
};

use crate::agents::{self, session::AgentSession};
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::agent_brand_icon;
use crate::base::motion;
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;
use crate::workspace::chrome::{LimitsPopover, level_color, opens_popup};

/// A clickable item of the status bar.
pub(in crate::workspace::chrome) fn status_item(id: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(20.))
        .px_1p5()
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(RADIUS_SM))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
}

impl Workspace {
    /// The session the status bar speaks of: the active chat's, else one waiting for the user,
    /// else one at work.
    fn status_session(&self, cx: &App) -> Option<Entity<AgentSession>> {
        let active = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.item.claude())
            .map(|chat| chat.read(cx).session().clone());
        let sessions = self.claude.read(cx).sessions();
        let first = |matches: fn(&AgentSession) -> bool| {
            sessions
                .iter()
                .find(|session| matches(session.read(cx)))
                .cloned()
        };
        active
            .or_else(|| {
                first(|session| session.model().status == flux_agent::Status::WaitingForUser)
            })
            .or_else(|| first(|session| session.model().is_working()))
    }

    /// The agent at work and what it does; a click goes to its chat. Nothing while no agent is.
    pub(in crate::workspace::chrome) fn agents_item(
        &self,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if !agents::enabled(cx) {
            return None;
        }
        let session = self.status_session(cx)?;
        let ui = Theme::ui(cx);
        let id = session.entity_id();
        let session = session.read(cx);
        let model = session.model();
        let (state, color) = match model.status {
            flux_agent::Status::WaitingForUser => (Some(tr("Waiting for you")), ui.warning),
            flux_agent::Status::Working { .. } | flux_agent::Status::Starting => {
                (Some(tr("Working…")), ui.text_muted)
            }
            flux_agent::Status::Idle if !model.entries.is_empty() => {
                (Some(tr("Done")), ui.text_muted)
            }
            _ => (None, ui.text_muted),
        };
        let agent = session.descriptor();
        let mut tooltip = agent.full_name.clone();
        if let Some(state) = state {
            tooltip.push_str(" — ");
            tooltip.push_str(state);
        }
        if let Some(usage) = model
            .context
            .filter(|_| session.capabilities().context_usage)
        {
            let percent = (usage.fraction() * 100.).round() as u32;
            tooltip.push('\n');
            tooltip.push_str(&trf("Context {0}%", &[&percent]));
        }
        let item = status_item("status-agent", ui)
            .tooltip(ui::tooltip(tooltip, None))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(agents::ShowSession(id)), cx)
            })
            .child(agent_brand_icon(agent, 13., ui))
            .child(
                div()
                    .text_color(color)
                    .child(state.map_or_else(|| agent.name.clone(), |state| state.to_string())),
            );
        Some(motion::Appear::fade().apply("agents-status", item))
    }

    /// How much of the subscription is used, of the agent at work or the default one: 5 hours and
    /// 7 days. A press shows every agent's limits.
    pub(in crate::workspace::chrome) fn limits_item(
        &self,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if !agents::enabled(cx) {
            return None;
        }
        let ui = Theme::ui(cx);
        let agent = self.status_session(cx).map_or_else(
            || {
                crate::base::agent_registry::default_factory(cx)
                    .descriptor()
                    .clone()
            },
            |session| session.read(cx).descriptor().clone(),
        );
        let limits = agents::limits_for(agent.id.as_str(), cx)?;
        let now = std::time::SystemTime::now();
        let mut tooltip = tr("Subscription Limits").to_string();
        let mut shares = Vec::new();
        for (label, window) in [
            (tr("5-hour limit"), limits.five_hour),
            (tr("Weekly limit"), limits.seven_day),
        ] {
            let Some(window) = window else {
                continue;
            };
            let percent = agents::percent(window.utilization);
            tooltip.push('\n');
            tooltip.push_str(&trf(
                "{0}: {1}%, resets {2}",
                &[&label, &percent, &agents::resets_in(window.resets_at, now)],
            ));
            if !shares.is_empty() {
                shares.push(div().text_color(ui.dim).child("·"));
            }
            shares.push(
                div()
                    .when_some(level_color(window.utilization, ui), |share, color| {
                        share.text_color(color)
                    })
                    .child(format!("{percent}%")),
            );
        }
        if shares.is_empty() {
            return None;
        }
        let item = status_item("status-limits", ui)
            .tooltip(ui::tooltip(tooltip, None))
            .child(agent_brand_icon(&agent, 13., ui))
            .children(shares);
        let item = opens_popup(
            item,
            |workspace| workspace.modal_is::<LimitsPopover>(),
            |workspace, event: &MouseDownEvent, window, cx| {
                let store = workspace.claude.clone();
                workspace.toggle_modal(window, cx, move |_, cx| LimitsPopover::new(store, cx));
                let bar = px(ui::metrics(cx).status_bar);
                let at = point(
                    event.position.x + px(24.),
                    window.viewport_size().height - bar,
                );
                workspace.anchor_modal_at(at, Corner::BottomRight);
            },
            cx,
        );
        Some(motion::Appear::fade().apply("limits-status", item))
    }
}
