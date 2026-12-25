//! The agents on the page of all of them: a row each, and a dot with a word for how an agent is.

use std::time::SystemTime;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, SharedString, div, px};

use crate::agents::{self, composer, region_status};
use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::implementations::agent_params::param_id;
use crate::frame::ui::settings_view::{AgentFacts, SettingsView};
use crate::i18n::tr;

/// The text of the row under its name.
const DETAIL: f32 = 11.5;

/// A dot and a word: how the agent is; one that is off is only that.
pub(super) fn state_line(facts: &AgentFacts, ui: UiColors) -> Div {
    let state = facts.state(SystemTime::now());
    let (label, color) = if facts.config.enabled {
        (state.label(), state.color(ui))
    } else {
        (tr("Turned off").into(), ui.text_muted)
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .whitespace_nowrap()
        .text_color(color)
        .child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(color))
        .child(label)
}

/// The mark of the default agent.
pub(super) fn default_tag(ui: UiColors) -> Div {
    ui::tag(tr("Your default"), ui)
}

/// Where the network is now, quiet unless it stops the agent; nothing while the check is off.
fn country_tag(facts: &AgentFacts, ui: UiColors) -> Option<Div> {
    let mark = region_status::mark(&facts.verdict, 11., "agent-row-region-pulse", ui)?;
    let code = match facts.verdict.location() {
        Some(location) => location.country.clone(),
        None if facts.verdict.blocks() => "?".to_string(),
        None => "…".to_string(),
    };
    let tag = ui::tag("", ui)
        .child(div().mr(px(5.)).child(mark))
        .child(code);
    Some(tag.when(facts.verdict.blocks(), |tag| {
        tag.bg(UiColors::tint(ui.error, 0.12)).text_color(ui.error)
    }))
}

/// What new sessions start with, when the user chose it, and how much of the limit is used.
fn details(facts: &AgentFacts) -> Vec<String> {
    if !facts.signed_in() {
        return vec![facts.agent().cli_label.clone()];
    }
    let mut details: Vec<String> = facts.runtime.tier.iter().cloned().collect();
    if let Some(model) = &facts.config.model {
        let known =
            facts.runtime.models.iter().find(|known| {
                known.id == *model || known.resolved.as_deref() == Some(model.as_str())
            });
        let name = known.map_or_else(
            || composer::model_label(model),
            |known| known.display_name.clone(),
        );
        // Without an effort of its own, sessions think at the default one.
        let effort = facts.config.effort.as_deref();
        let effort = effort.unwrap_or(agents::DEFAULT_EFFORT);
        let effort = composer::effort_short(effort, &facts.runtime.efforts);
        details.push(format!("{name} ({effort})"));
    }
    let five_hour = facts.limits.as_ref().and_then(|limits| limits.five_hour);
    if let Some(window) = five_hour {
        details.push(format!(
            "{} — {} %",
            tr("5h"),
            agents::percent(window.utilization)
        ));
    }
    details
}

/// A row leads to the agent's page; its switch turns the agent on and off.
pub(super) fn agent_row(facts: &AgentFacts, cx: &mut Context<SettingsView>) -> AnyElement {
    let ui = Theme::ui(cx);
    let id: SharedString = facts.id().to_string().into();
    let on = facts.config.enabled;
    let agent = facts.agent();
    let name = div()
        .flex()
        .items_center()
        .gap(px(7.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(agent.full_name.clone()),
        )
        .when(facts.main, |name| name.child(default_tag(ui)))
        .when(on, |name| name.children(country_tag(facts, ui)));
    let details = on.then(|| {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(details(facts).join(" · "))
    });
    let text = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(name)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(DETAIL))
                .text_color(ui.text_muted)
                .child(state_line(facts, ui))
                .children(details),
        );
    let switched = param_id(&id, "enabled");
    let agent_id = id.clone();
    let switch = div()
        .id(switched.clone())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.turn_agent(&agent_id, !on, window, cx);
        }))
        .child(ui::switch(
            SharedString::from(format!("{switched}-switch")),
            on,
            ui,
        ));
    div()
        .id(SharedString::from(format!("agent-row-{id}")))
        .w_full()
        .min_h(px(58.))
        .px(px(14.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(12.))
        .cursor_pointer()
        .hover(move |row| row.bg(ui.hover))
        .on_click(cx.listener(move |view, _, window, cx| {
            view.select(Section::Agent(id.clone()), window, cx)
        }))
        .child(
            icons::agent_avatar_tile(agent, 30., 18., 9., ui).when(!on, |tile| tile.opacity(0.5)),
        )
        .child(text)
        .child(switch)
        .child(icon(IconName::ChevronRight, ui.dim).size(px(14.)))
        .into_any_element()
}

/// In the place of the choice of the default agent while there is nothing to choose from.
pub(super) fn none_enabled(ui: UiColors) -> AnyElement {
    div()
        .w_full()
        .px(px(14.))
        .py(px(12.))
        .flex()
        .gap(px(10.))
        .text_color(ui.text_muted)
        .child(icon(IconName::Info, ui.text_muted).size(px(16.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(tr("No agent enabled — buttons show “Connect an agent…”")),
        )
        .into_any_element()
}

/// The line under the agent's name on its page: how it is, who is signed in, what answers.
pub(super) fn meta(facts: &AgentFacts, ui: UiColors) -> Div {
    let program = &facts.agent().cli_label;
    let program = match facts.version() {
        Some(version) => format!("{program} {version}"),
        None => program.clone(),
    };
    let parts = facts
        .account()
        .map(str::to_string)
        .into_iter()
        .chain(facts.runtime.tier.clone().filter(|_| facts.signed_in()))
        .chain(std::iter::once(program));
    div()
        .mt(px(3.))
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(14.))
        .gap_y(px(3.))
        .text_size(px(12.))
        .text_color(ui.text_muted)
        .child(state_line(facts, ui))
        .children(parts.map(|part| div().flex_none().max_w_full().truncate().child(part)))
}
