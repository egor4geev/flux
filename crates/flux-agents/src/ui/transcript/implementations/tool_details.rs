//! What a call opens to under its line.

use flux_agent::{EntryId, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};
use serde_json::Value;

use crate::model::transcript::{Item, agent_answer, agent_progress, chat_items, clip_chars, host};
use crate::ui::transcript::Renderer;
use crate::ui::transcript::implementations::renderer::{TOOL_PREVIEW_MAX_H, TOOL_PREVIEW_MAX_W};
use flux_base::icons::{IconName, icon};
use flux_base::markdown;
use flux_base::theme;

/// How many of the pages a search found a step lists.
const LISTED_PAGES: usize = 10;

impl Renderer<'_> {
    /// What a tool call has to show besides its line; `None` — nothing.
    pub(in crate::ui::transcript) fn details_body(
        &self,
        id: EntryId,
        tool: &ToolEntry,
    ) -> Option<AnyElement> {
        if self.plugin_tools.of_step(&tool.name).is_some() {
            return self.plugin_details(id, tool);
        }
        let structured = tool
            .result
            .as_ref()
            .and_then(|result| result.structured.as_ref());
        match &tool.call {
            ToolCall::Subagent { prompt, .. } => self.agent_details(tool, prompt),
            ToolCall::Command { command, .. } => self.command_body(id, tool, command, None),
            ToolCall::WebSearch { .. } => self
                .found_pages(id, structured)
                .or_else(|| self.result_body(id, tool)),
            ToolCall::WebFetch { .. } => structured
                .and_then(|result| result["result"].as_str())
                .filter(|answer| !answer.trim().is_empty())
                .map(|answer| {
                    markdown::render(&markdown::parse(answer), self.ui.text_muted, self.theme)
                })
                .or_else(|| self.result_body(id, tool)),
            ToolCall::Read { .. }
            | ToolCall::TaskCreate { .. }
            | ToolCall::TaskUpdate { .. }
            | ToolCall::EnterPlanMode
            | ToolCall::Skill { .. } => {
                // Their results say nothing the line doesn't, unless they failed or have pictures.
                let pictures = tool
                    .result
                    .as_ref()
                    .is_some_and(|result| !result.images.is_empty());
                match tool.state == ToolState::Failed || pictures {
                    true => self.result_body(id, tool),
                    false => None,
                }
            }
            ToolCall::TodoWrite { todos } => Some(self.todos(todos)),
            _ => self.result_body(id, tool),
        }
    }

    /// A plugin's step opens to its excerpts (what the agent read) and pictures, else to what the
    /// agent got.
    fn plugin_details(&self, id: EntryId, tool: &ToolEntry) -> Option<AnyElement> {
        let excerpt = self
            .plugin_tools
            .output(&tool.tool_use_id)
            .and_then(|output| output.excerpt.clone())
            .filter(|_| tool.state != ToolState::Failed);
        let Some(blocks) = excerpt else {
            return self.result_body(id, tool);
        };
        let pictures =
            self.tool_images_strip(id, tool, TOOL_PREVIEW_MAX_W, TOOL_PREVIEW_MAX_H, true);
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .text_size(px(theme::TEXT_SM))
                .children(pictures)
                .child(markdown::render(&blocks, self.ui.text_muted, self.theme))
                .into_any_element(),
        )
    }

    /// A subagent of a subagent: its task, its steps, how far it got, its answer.
    fn agent_details(&self, tool: &ToolEntry, prompt: &str) -> Option<AnyElement> {
        if tool.children.is_empty() && tool.result.is_none() {
            return None;
        }
        let ui = self.ui;
        let small = || div().text_size(px(theme::TEXT_XS)).text_color(ui.dim);
        let answer = agent_answer(tool).filter(|_| tool.children.is_empty());
        let children = &tool.children;
        let steps = chat_items(children, false)
            .into_iter()
            .map(|item| match item {
                Item::Entry(index) => self.entry(&children[index], 1),
                Item::Group { start, end } => self.group(&children[start..end], 1),
            });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(small().child(clip_chars(prompt, 240)))
                .children(steps)
                .children(agent_progress(tool).map(|progress| small().mt_1().child(progress)))
                .children(answer.map(|answer| {
                    div()
                        .mt_1()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(clip_chars(&answer, 600))
                }))
                .into_any_element(),
        )
    }

    /// The pages a web search found; a click opens one in the browser.
    fn found_pages(&self, id: EntryId, structured: Option<&Value>) -> Option<AnyElement> {
        let ui = self.ui;
        let pages: Vec<(String, String)> = structured?["results"]
            .as_array()?
            .iter()
            .flat_map(|result| result["content"].as_array().into_iter().flatten())
            .filter_map(|link| {
                Some((
                    link["title"].as_str()?.to_string(),
                    link["url"].as_str()?.to_string(),
                ))
            })
            .take(LISTED_PAGES)
            .collect();
        if pages.is_empty() {
            return None;
        }
        let page = |(index, (title, url)): (usize, (String, String))| {
            let place = host(&url);
            div()
                .id(("claude-link", (id as usize) * 16 + index))
                .min_h(px(24.))
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM))
                .cursor_pointer()
                .hover(|style| style.underline())
                .on_click(move |_, _, cx| cx.open_url(&url))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(ui.accent_text)
                        .child(title),
                )
                .child(div().flex_none().text_color(ui.text_muted).child(place))
        };
        Some(
            div()
                .flex()
                .flex_col()
                .children(pages.into_iter().enumerate().map(page))
                .into_any_element(),
        )
    }

    fn todos(&self, todos: &[flux_agent::TaskItem]) -> AnyElement {
        let ui = self.ui;
        div()
            .flex()
            .flex_col()
            .children(todos.iter().map(|todo| {
                let (name, color, text) = match todo.status {
                    flux_agent::TaskStatus::Completed => {
                        (IconName::CheckCircle, ui.success, ui.text_muted)
                    }
                    flux_agent::TaskStatus::InProgress => {
                        (IconName::Clock, ui.accent_text, ui.foreground)
                    }
                    flux_agent::TaskStatus::Pending => (IconName::Dot, ui.text_muted, ui.text_soft),
                };
                div()
                    .min_h(px(25.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(theme::TEXT_MD))
                    .text_color(text)
                    .child(icon(name, color).size(px(14.)))
                    .child(div().flex_1().min_w_0().child(todo.subject.clone()))
            }))
            .into_any_element()
    }
}
