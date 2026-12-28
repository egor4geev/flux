use flux_agent::{EntryKind, Session, Status, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::model::transcript::{
    activity_label, agent_progress, agent_running, clip_chars, format_elapsed, format_tokens,
    tool_display_name,
};
use crate::ui::transcript::{CARD_RADIUS, column, pulse};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::theme::{self, UiColors};

/// The line under the conversation while Claude works: what it does, for how long, Esc to stop;
/// a question that waits says so itself, above the message field.
pub(in crate::ui::transcript) fn activity_line(
    model: &Session,
    descriptor: &flux_agent::AgentDescriptor,
    ui: UiColors,
) -> Option<AnyElement> {
    let row = || {
        div()
            .w_full()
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
                        .flex_none()
                        .text_color(ui.dim)
                        .child(details.join(" · ")),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(tr("esc — stop")),
                )
        }
        Status::Starting if !model.entries.is_empty() => {
            row().child(pulse("claude-starting", ui)).child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.foreground)
                    .child(trf("Starting {0}…", &[&descriptor.name])),
            )
        }
        _ => return None,
    };
    Some(column(line).flex_none().into_any_element())
}

/// Under a subagent's conversation while it works: the tool it runs (or that it thinks), its
/// count of tool uses and tokens so far (part 10.2).
pub(in crate::ui::transcript) fn agent_activity_line(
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
                .w_full()
                .min_w_0()
                .h(px(30.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(pulse("claude-agent-activity", ui))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(ui.foreground)
                        .child(label),
                )
                .children(
                    details.map(|details| div().flex_none().text_color(ui.dim).child(details)),
                ),
        )
        .flex_none()
        .into_any_element(),
    )
}

/// The task Claude gave a subagent, on top of the subagent's conversation (part 10.2).
pub(in crate::ui::transcript) fn agent_task(tool: &ToolEntry, ui: UiColors) -> AnyElement {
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
        .border_color(ui.divider)
        .bg(ui.input_background)
        .child(ui::section_label(tr("Task from Claude"), ui))
        .child(
            div()
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.foreground)
                .child(clip_chars(prompt.trim(), 2000)),
        )
        .into_any_element()
}

/// An empty session: what to ask, and how.
pub(in crate::ui::transcript) fn empty_state(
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
    crate::chat::draft_screen(
        div()
            .flex_none()
            .text_size(px(theme::TEXT_SM))
            .child(if starting {
                div()
                    .opacity(0.55)
                    .child(flux_base::icons::agent_brand_icon(descriptor, 28., ui))
                    .into_any_element()
            } else {
                flux_base::icons::agent_brand_icon(descriptor, 28., ui)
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
