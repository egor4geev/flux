//! A subagent in the conversation: what it does, how far it got, its latest steps or its answer.

use flux_agent::{Entry, EntryId, EntryKind, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, div, px};

use crate::model::transcript::{
    agent_card_answer, agent_progress, agent_running, agent_totals, clip_chars, first_line,
    is_hidden, tool_summary,
};
use crate::ui::transcript::{CARD_RADIUS, Renderer, pulse, state_mark};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme;

/// A running subagent's latest steps on its card.
const AGENT_STEPS: usize = 3;

impl Renderer<'_> {
    /// A subagent: what it does and how far it got — its latest steps while it runs, its answer
    /// when done — and Watch / Open for its whole conversation.
    pub(in crate::ui::transcript) fn agent_card(
        &self,
        id: EntryId,
        tool: &ToolEntry,
    ) -> AnyElement {
        let ui = self.ui;
        let running = agent_running(tool);
        // While it runs: its latest steps; done: its answer, in short.
        let steps: Vec<AnyElement> = if running {
            let shown: Vec<&Entry> = tool
                .children
                .iter()
                .filter(|child| {
                    matches!(child.kind, EntryKind::Tool(_) | EntryKind::Text { .. })
                        && !is_hidden(&child.kind)
                })
                .collect();
            shown[shown.len().saturating_sub(AGENT_STEPS)..]
                .iter()
                .map(|child| self.agent_step(child))
                .collect()
        } else {
            Vec::new()
        };
        let answer = agent_card_answer(tool).map(|answer| self.marked(id, answer));
        let opens = running || !tool.children.is_empty() || answer.is_some();
        let body = (!steps.is_empty() || answer.is_some()).then(|| {
            div()
                .pl(px(22.))
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .children(steps)
                .children(answer.map(|answer| div().w_full().min_w_0().child(answer)))
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .child(self.agent_head(id, tool, running, opens))
            .children(body)
            .into_any_element()
    }

    /// The card's line: the task, the kind of the agent, how far it got, Watch / Open.
    fn agent_head(
        &self,
        id: EntryId,
        tool: &ToolEntry,
        running: bool,
        opens: bool,
    ) -> impl IntoElement {
        let ui = self.ui;
        let (description, kind, prompt, background) = match &tool.call {
            ToolCall::Subagent {
                description,
                subagent_type,
                prompt,
                background,
            } => (
                description.as_str(),
                subagent_type.as_deref(),
                prompt.as_str(),
                *background,
            ),
            _ => ("", None, "", false),
        };
        let mark = match tool.state {
            _ if running => Some(pulse(("claude-agent-pulse", id), ui).into_any_element()),
            ToolState::Done => {
                let done = icon(IconName::CheckCircle, ui.success).size(px(14.));
                Some(done.into_any_element())
            }
            state => state_mark(state, ui),
        };
        let meta = match running {
            true => agent_progress(tool),
            false => tool
                .result
                .as_ref()
                .and_then(|result| result.structured.as_ref())
                .filter(|result| result["status"] == "completed")
                .and_then(agent_totals),
        };
        let dim = |text: String| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(text)
        };
        let kind = kind.filter(|kind| *kind != "general-purpose");
        let open = opens.then(|| {
            let chat = self.chat.clone();
            div()
                .id(("claude-agent-open", id))
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(|style| style.underline())
                .child(if running { tr("Watch") } else { tr("Open") })
                .on_click(move |_, window, cx| {
                    chat.update(cx, |chat, cx| chat.open_agent(id, window, cx))
                        .ok();
                })
        });
        div()
            .id(("claude-agent-title", id))
            .w_full()
            .min_w_0()
            .min_h(px(20.))
            .flex()
            .items_center()
            .gap(px(8.))
            .tooltip(ui::tooltip(clip_chars(prompt, 400), None))
            .child(icon(IconName::CornerDownRight, ui.text_muted).size(px(14.)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_MD))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(description.to_string()),
            )
            .children(kind.map(|kind| dim(kind.to_string())))
            .when(background, |row| {
                row.child(dim(tr("in the background").to_string()))
            })
            .child(div().flex_1())
            .children(meta.map(dim))
            .children(mark)
            .children(open)
    }

    /// A step of a running subagent on its card: quiet, one line.
    fn agent_step(&self, entry: &Entry) -> AnyElement {
        let ui = self.ui;
        let (glyph, title, detail, running) = match &entry.kind {
            EntryKind::Tool(tool) => {
                let summary = tool_summary(tool, self.root, self.tasks);
                let running = matches!(tool.state, ToolState::Streaming | ToolState::Running);
                (
                    summary.icon,
                    summary.title.to_string(),
                    summary.detail,
                    running,
                )
            }
            EntryKind::Text { text, .. } => {
                (IconName::Chat, String::new(), first_line(text), false)
            }
            _ => (IconName::Dot, String::new(), String::new(), false),
        };
        let color = if running { ui.accent } else { ui.text_muted };
        div()
            .h(px(20.))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(icon(glyph, color).size(px(12.)))
            .when(!title.is_empty(), |row| {
                row.child(div().flex_none().text_color(ui.text_soft).child(title))
            })
            .child(div().min_w_0().truncate().child(detail))
            .into_any_element()
    }
}
