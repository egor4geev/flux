use flux_agent::{ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Hsla, SharedString, div, px};

use crate::chat::AgentChat;
use crate::composer::{AgentTarget, model_label};
use crate::transcript;
use crate::ui::agent_view::{Back, Head, crumb, head_over, live_crumb, stop_button};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};

/// The top of a subagent's conversation: the crumbs back, who works on what and how it goes, Stop
/// while it works.
pub fn render_header(chat: &AgentChat, cx: &mut Context<AgentChat>) -> Option<AnyElement> {
    let current = chat.agents.last()?;
    let ui = Theme::ui(cx);
    let session = chat.session().read(cx);
    let title: SharedString = session.title();
    let model = session.model();
    let tool = transcript::find_tool(&model.entries, current.tool)?;
    let agent = session.descriptor().name.clone();
    let mut crumbs: Vec<AnyElement> = vec![
        live_crumb(crumb("claude-agent-crumb-session", title, true, ui), ui)
            .tooltip(ui::tooltip(
                tr("Back to the Session"),
                ui::shortcut_for(&Back, cx),
            ))
            .on_click(
                cx.listener(|chat, _: &ClickEvent, window, cx| chat.agent_crumb(0, window, cx)),
            )
            .into_any_element(),
    ];
    // Subagents above the one in sight: crumbs too.
    let above = &chat.agents[..chat.agents.len() - 1];
    for (level, agent) in above.iter().enumerate() {
        let Some(call) = transcript::find_tool(&model.entries, agent.tool) else {
            continue;
        };
        crumbs.push(chevron(ui));
        let crumb = crumb(
            ("claude-agent-crumb", level),
            agent_description(call),
            false,
            ui,
        );
        crumbs.push(
            live_crumb(crumb, ui)
                .on_click(cx.listener(move |chat, _: &ClickEvent, window, cx| {
                    chat.agent_crumb(level + 1, window, cx)
                }))
                .into_any_element(),
        );
    }
    let target = current.tool;
    let running = transcript::agent_is_running(tool);
    let stop = running.then(|| {
        stop_button("claude-agent-stop", ui)
            .on_click(cx.listener(move |chat, _: &ClickEvent, window, cx| {
                chat.confirm_stop_agent(target, window, cx)
            }))
            .into_any_element()
    });
    let (mark, color, state) = agent_state(tool, &agent, ui);
    let head = Head {
        icon: icon(IconName::Agent, ui.text_muted)
            .size(px(15.))
            .into_any_element(),
        title: agent_description(tool).into(),
        meta: agent_meta(agent_kind(tool), tool.input["model"].as_str()),
        mark,
        color,
        state: state.into(),
        // While it works, the line under the conversation says how far it got.
        totals: (!running)
            .then(|| transcript::agent_totals_label(tool))
            .flatten(),
        place: None,
        stop,
    };
    Some(head_over(crumbs, head, ui))
}

/// How a subagent of the conversation goes: its mark (`None` — it works), the color, the words.
fn agent_state(tool: &ToolEntry, agent: &str, ui: UiColors) -> (Option<IconName>, Hsla, String) {
    if transcript::agent_is_running(tool) {
        let words = match is_background(tool) {
            true => tr("The agent works in the background").to_string(),
            false => trf("The agent works — {0} waits for its answer", &[&agent]),
        };
        return (None, ui.accent_text, words);
    }
    match tool.state {
        ToolState::Failed | ToolState::Denied => (
            Some(IconName::Error),
            ui.error,
            tr("The agent failed").to_string(),
        ),
        ToolState::Interrupted => (
            Some(IconName::Stop),
            ui.text_muted,
            tr("The agent was stopped").to_string(),
        ),
        _ => (
            Some(IconName::CheckCircle),
            ui.success,
            trf("The agent is done — its answer went to {0}", &[&agent]),
        ),
    }
}

/// Its kind, unless it is the usual one, and the model it was given.
fn agent_meta(kind: Option<&str>, model: Option<&str>) -> Vec<String> {
    kind.filter(|kind| *kind != "general-purpose")
        .map(str::to_string)
        .into_iter()
        .chain(model.map(model_label))
        .collect()
}

fn agent_kind(tool: &ToolEntry) -> Option<&str> {
    match &tool.call {
        ToolCall::Subagent { subagent_type, .. } => subagent_type.as_deref(),
        _ => None,
    }
}

fn is_background(tool: &ToolEntry) -> bool {
    matches!(
        tool.call,
        ToolCall::Subagent {
            background: true,
            ..
        }
    )
}

/// Nothing stands under a subagent's conversation: the card on top says how it goes.
pub fn render_footer(_: &AgentChat, _: &mut Context<AgentChat>) -> Option<AnyElement> {
    None
}

/// The subagent of the Agent call `tool` as a field's addressee: its id from the result (a
/// finished or resumed call) or from its task (`task_started`, while it runs).
pub(in crate::ui::agent_view) fn agent_target(
    tool: &ToolEntry,
    task_id: Option<&str>,
) -> AgentTarget {
    let from_result = tool
        .result
        .as_ref()
        .and_then(|result| result.structured.as_ref())
        .and_then(|structured| structured["agentId"].as_str());
    AgentTarget {
        description: agent_description(tool),
        agent_id: from_result.or(task_id).map(str::to_string),
        waits: !is_background(tool) && transcript::agent_is_running(tool),
    }
}

pub(in crate::ui::agent_view) fn agent_description(tool: &ToolEntry) -> String {
    match &tool.call {
        ToolCall::Subagent { description, .. } if !description.trim().is_empty() => {
            description.clone()
        }
        _ => tr("Agent").to_string(),
    }
}

fn chevron(ui: UiColors) -> AnyElement {
    div()
        .flex_none()
        .child(icon(IconName::ChevronRight, ui.dim).size(px(12.)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_kind_is_not_named() {
        assert!(agent_meta(Some("general-purpose"), None).is_empty());
        assert_eq!(
            agent_meta(Some("Explore"), Some("haiku")),
            ["Explore", "Haiku"]
        );
    }
}
