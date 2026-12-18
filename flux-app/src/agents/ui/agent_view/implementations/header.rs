use flux_agent::{ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, px};

use crate::agents::chat::ClaudeChat;
use crate::agents::composer::AgentTarget;
use crate::agents::transcript;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};

/// The bar over a subagent's conversation: the crumbs back, the subagent's kind and model, its
/// totals, Stop while it works.
pub fn render_header(chat: &ClaudeChat, cx: &mut Context<ClaudeChat>) -> Option<AnyElement> {
    let current = chat.agents.last()?;
    let ui = Theme::ui(cx);
    let session = chat.session().read(cx);
    let title: SharedString = session.title();
    let model = session.model();
    let tool = transcript::find_tool(&model.entries, current.tool)?;
    let running = transcript::agent_is_running(tool);
    let mut crumbs: Vec<AnyElement> = vec![
        div()
            .id("claude-agent-crumb-session")
            .flex_shrink()
            .min_w(px(48.))
            .max_w(px(200.))
            .h(px(26.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(ui::RADIUS_SM))
            .text_color(ui.text_muted)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            .tooltip(ui::tooltip(tr("Back to the Session"), Some("Esc".into())))
            .child(icon(IconName::ArrowLeft, ui.text_muted).size(px(14.)))
            .child(div().min_w_0().truncate().child(title))
            .on_click(
                cx.listener(|chat, _: &ClickEvent, window, cx| chat.agent_crumb(0, window, cx)),
            )
            .into_any_element(),
    ];
    // Subagents above the one in sight: crumbs too.
    for (level, agent) in chat.agents.iter().enumerate() {
        let Some(call) = transcript::find_tool(&model.entries, agent.tool) else {
            continue;
        };
        crumbs.push(chevron(ui));
        let description = agent_description(call);
        if level + 1 == chat.agents.len() {
            crumbs.push(current_crumb(call, &description, ui));
        } else {
            crumbs.push(
                div()
                    .id(("claude-agent-crumb", level))
                    .flex_shrink()
                    .min_w(px(40.))
                    .max_w(px(160.))
                    .h(px(26.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .rounded(px(ui::RADIUS_SM))
                    .text_color(ui.text_muted)
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    .child(div().min_w_0().truncate().child(description))
                    .on_click(cx.listener(move |chat, _: &ClickEvent, window, cx| {
                        chat.agent_crumb(level + 1, window, cx)
                    }))
                    .into_any_element(),
            );
        }
    }
    let target = current.tool;
    let stop = running.then(|| {
        div()
            .id("claude-agent-stop")
            .flex_none()
            .h(px(24.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(UiColors::tint(ui.foreground, 0.09))
            .bg(UiColors::tint(ui.foreground, 0.06))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .child(icon(IconName::Stop, ui.error).size(px(12.)))
            .child(tr("Stop"))
            .on_click(cx.listener(move |chat, _: &ClickEvent, _, cx| chat.stop_agent(target, cx)))
    });
    Some(
        div()
            .flex_none()
            .h(px(40.))
            .pl(px(8.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(4.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_MD))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .overflow_hidden()
                    .children(crumbs),
            )
            .children(stop)
            .into_any_element(),
    )
}

/// The line under a subagent's conversation: that Claude waits for it (or how it ended), Esc back.
pub fn render_footer(chat: &ClaudeChat, cx: &mut Context<ClaudeChat>) -> Option<AnyElement> {
    let current = chat.agents.last()?;
    let ui = Theme::ui(cx);
    let model = chat.session().read(cx).model();
    let tool = transcript::find_tool(&model.entries, current.tool)?;
    let background = matches!(
        tool.call,
        ToolCall::Subagent {
            background: true,
            ..
        }
    );
    let totals = transcript::agent_totals_label(tool);
    let (mark, label): (AnyElement, String) = if transcript::agent_is_running(tool) {
        (
            div()
                .size(px(7.))
                .rounded(px(3.5))
                .bg(ui.accent)
                .into_any_element(),
            if background {
                tr("The agent works in the background").to_string()
            } else {
                tr("The agent works — Claude waits for its answer").to_string()
            },
        )
    } else {
        match tool.state {
            ToolState::Failed | ToolState::Denied => (
                icon(IconName::Error, ui.error)
                    .size(px(14.))
                    .into_any_element(),
                tr("The agent failed").to_string(),
            ),
            ToolState::Interrupted => (
                icon(IconName::Stop, ui.dim)
                    .size(px(13.))
                    .into_any_element(),
                tr("The agent was stopped").to_string(),
            ),
            _ => (
                icon(IconName::CheckCircle, ui.success)
                    .size(px(14.))
                    .into_any_element(),
                tr("The agent is done — its answer went to Claude").to_string(),
            ),
        }
    };
    Some(
        transcript::column(
            div()
                .h(px(44.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(mark)
                .child(div().flex_shrink().min_w_0().truncate().child(label))
                .children(totals.map(|totals| {
                    div()
                        .flex_shrink()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(totals)
                }))
                .child(div().flex_1())
                .child(ui::keycap("Esc", ui))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(tr("back to the session")),
                ),
        )
        .flex_none()
        .border_t_1()
        .border_color(ui.divider)
        .into_any_element(),
    )
}

/// The crumb of the subagent in sight: its icon, «Agent · its task», its kind and model.
fn current_crumb(tool: &ToolEntry, description: &str, ui: UiColors) -> AnyElement {
    let (kind, model) = match &tool.call {
        ToolCall::Subagent { subagent_type, .. } => (
            subagent_type.clone(),
            tool.input["model"].as_str().map(str::to_string),
        ),
        _ => (None, None),
    };
    let meta: Vec<String> = kind.into_iter().chain(model).collect();
    div()
        .flex_1()
        .min_w_0()
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(7.))
        .child(
            div()
                .flex_none()
                .size(px(20.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .justify_center()
                .bg(UiColors::tint(ui.accent, 0.2))
                .child(icon(IconName::Agent, ui.accent_text).size(px(12.))),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(trf("Agent · {0}", &[&description])),
        )
        .when(!meta.is_empty(), |crumb| {
            crumb.child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(meta.join(" · ")),
            )
        })
        .into_any_element()
}

/// The subagent of the Agent call `tool` as a field's addressee: its id from the result (a
/// finished or resumed call) or from its task (`task_started`, while it runs).
pub(in crate::agents::ui::agent_view) fn agent_target(
    tool: &ToolEntry,
    task_id: Option<&str>,
) -> AgentTarget {
    let from_result = tool
        .result
        .as_ref()
        .and_then(|result| result.structured.as_ref())
        .and_then(|structured| structured["agentId"].as_str());
    let background = matches!(
        tool.call,
        ToolCall::Subagent {
            background: true,
            ..
        }
    );
    AgentTarget {
        description: agent_description(tool),
        agent_id: from_result.or(task_id).map(str::to_string),
        waits: !background && transcript::agent_is_running(tool),
    }
}

fn agent_description(tool: &ToolEntry) -> String {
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
