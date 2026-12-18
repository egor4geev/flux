use flux_agent::{Activity, EntryKind, Session, Status, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::agents::ui::transcript::{
    AVATAR, CARD_RADIUS, agent_progress, agent_running, clip_chars, column, first_line,
    format_elapsed, format_tokens, pulse, tool_display_name,
};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};

pub(in crate::agents::ui::transcript) const AVATAR_GAP: f32 = 10.;

/// The line under the conversation while Claude works: what it does, for how long, Esc to stop;
/// while a question waits — that it waits for the user. It keeps to Claude's side of the column.
pub(in crate::agents::ui::transcript) fn activity_line(
    model: &Session,
    descriptor: &flux_agent::AgentDescriptor,
    ui: UiColors,
) -> Option<AnyElement> {
    let row = || {
        div()
            .flex_1()
            .min_w_0()
            .h(px(30.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
    };
    let line = match &model.status {
        Status::Working { since, activity } => {
            let (label, tokens) = activity_label(activity, model);
            let mut details = vec![format_elapsed(since.elapsed())];
            if let Some(tokens) = tokens.filter(|tokens| *tokens > 0) {
                details.push(trf("{0} tokens", &[&format_tokens(tokens)]));
            }
            row()
                .child(pulse("claude-activity", ui))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(ui.foreground)
                        .child(label),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(ui.dim)
                        .child(details.join(" · ")),
                )
                .child(div().flex_1())
                .child(ui::keycap("Esc", ui))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(tr("to stop")),
                )
        }
        Status::WaitingForUser => row()
            .child(icon(IconName::Question, ui.warning).size(px(14.)))
            .child(
                div()
                    .text_color(ui.warning)
                    .child(tr("Waiting for your answer")),
            ),
        Status::Starting if !model.entries.is_empty() => row()
            .child(pulse("claude-starting", ui))
            .child(trf("Starting {0}…", &[&descriptor.name])),
        _ => return None,
    };
    Some(
        column(
            div()
                .flex()
                .gap(px(AVATAR_GAP))
                .child(div().flex_none().w(px(AVATAR)))
                .child(line),
        )
        .flex_none()
        .into_any_element(),
    )
}

/// Under a subagent's conversation while it works: the tool it runs (or that it thinks), its
/// count of tool uses and tokens so far (part 10.2).
pub(in crate::agents::ui::transcript) fn agent_activity_line(
    tool: &ToolEntry,
    ui: UiColors,
) -> Option<AnyElement> {
    if !agent_running(tool) {
        return None;
    }
    let running = tool
        .children
        .iter()
        .rev()
        .find_map(|child| match &child.kind {
            EntryKind::Tool(call)
                if matches!(call.state, ToolState::Streaming | ToolState::Running) =>
            {
                Some(call.name.clone())
            }
            _ => None,
        });
    let label = match running.or_else(|| tool.task.as_ref()?.last_tool.clone()) {
        Some(name) => trf("Running {0}…", &[&tool_display_name(&name)]),
        None => tr("Thinking…").to_string(),
    };
    let details = agent_progress(tool);
    Some(
        column(
            div()
                .flex()
                .gap(px(AVATAR_GAP))
                .child(div().flex_none().w(px(AVATAR)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(30.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(pulse("claude-agent-activity", ui))
                        .child(div().flex_none().text_color(ui.foreground).child(label))
                        .children(details.map(|details| {
                            div().min_w_0().truncate().text_color(ui.dim).child(details)
                        })),
                ),
        )
        .flex_none()
        .into_any_element(),
    )
}

/// The task Claude gave a subagent, on top of the subagent's conversation (part 10.2).
pub(in crate::agents::ui::transcript) fn agent_task(tool: &ToolEntry, ui: UiColors) -> AnyElement {
    let prompt = match &tool.call {
        ToolCall::Subagent { prompt, .. } => prompt.as_str(),
        _ => "",
    };
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_dashed()
        .border_color(UiColors::tint(ui.accent, 0.35))
        .bg(UiColors::tint(ui.accent, 0.05))
        .child(ui::section_label(tr("Task from Claude"), ui))
        .child(
            div()
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.foreground)
                .child(clip_chars(prompt.trim(), 2000)),
        )
        .into_any_element()
}

/// What Claude does, and the tokens to show next to it.
fn activity_label(activity: &Activity, model: &Session) -> (String, Option<u64>) {
    match activity {
        Activity::Thinking { tokens } => (tr("Thinking…").to_string(), Some(*tokens)),
        Activity::Responding => (tr("Writing…").to_string(), None),
        Activity::Tool(name) if name == "Generating image" => (tr("Generating…").into(), None),
        // One line: the status row has the height of one, and a script would run under the box.
        // The template ends with its own "…": a name cut short ("ls …") doesn't add another.
        Activity::Tool(name) => {
            let name = first_line(name);
            let name = name.trim_end_matches('…').trim_end();
            (trf("Running {0}…", &[&tool_display_name(name)]), None)
        }
        Activity::Compacting => (tr("Compacting the conversation…").to_string(), None),
        Activity::Retrying { attempt, max } => {
            (trf("Retrying ({0} of {1})…", &[attempt, max]), None)
        }
        Activity::Requesting => {
            let label = if model.pending.is_empty() {
                tr("Working…")
            } else {
                tr("Waiting for your answer")
            };
            (label.to_string(), None)
        }
    }
}

/// An empty session: what to ask, and how.
pub(in crate::agents::ui::transcript) fn empty_state(
    descriptor: &flux_agent::AgentDescriptor,
    starting: bool,
    ui: UiColors,
) -> AnyElement {
    let tip = |keys: AnyElement, text: &str| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .w(px(64.))
                    .flex()
                    .justify_end()
                    .child(keys),
            )
            .child(div().text_color(ui.text_muted).child(text.to_string()))
    };
    crate::agents::chat::draft_screen(
        div()
            .flex_none()
            .text_size(px(theme::TEXT_SM))
            .child(if starting {
                div()
                    .opacity(0.55)
                    .child(crate::base::icons::agent_brand_icon(descriptor, 28., ui))
                    .into_any_element()
            } else {
                crate::base::icons::agent_brand_icon(descriptor, 28., ui)
            })
            .child(
                div()
                    .text_size(px(theme::TEXT_LG))
                    .text_color(ui.foreground)
                    .child(if starting {
                        trf("Starting {0}…", &[&descriptor.name])
                    } else {
                        trf("Ask {0} about this project", &[&descriptor.name])
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(tip(
                        ui::keys("⌥⌘K", ui).into_any_element(),
                        tr("Add the editor's selection"),
                    ))
                    .child(tip(
                        ui::keycap("@", ui).into_any_element(),
                        tr("Mention a file"),
                    ))
                    .child(tip(
                        ui::keycap("/", ui).into_any_element(),
                        tr("Commands and skills"),
                    ))
                    .child(tip(
                        ui::keycap("Esc", ui).into_any_element(),
                        &trf("Stop {0}", &[&descriptor.name]),
                    )),
            ),
    )
}
