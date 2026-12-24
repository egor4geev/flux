//! The agent's side of the conversation: who speaks, and the timeline of its steps.

use std::path::Path;
use std::time::Duration;

use flux_agent::{Entry, EntryId, EntryKind, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, SharedString, div, px};

use crate::chat::AgentChatEvent;
use crate::model::composer::{effort_short, reported_model_name};
use crate::model::transcript::{
    BackgroundRun, CallPath, FoldKey, StepRow, background_run, exit_code, first_line,
    group_summary, is_long_run, plugin_group_title, plugin_icon, plugin_of, plugin_summary,
    shell_command_chain, stands_out, step_rows, step_title, thinking_label, tool_summary,
};
use crate::ui::blocks::{self, Step};
use crate::ui::transcript::{
    AVATAR, Redraw, Renderer, agent_avatar, avatar, note, pulse, state_mark, tool_color,
};
use flux_base::components::RADIUS_XS;
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, IconSource, file_icon, icon, source_icon};
use flux_base::markdown;
use flux_base::theme;
use flux_editor::api::Location;

impl Renderer<'_> {
    /// The agent's side: where its turn starts, its avatar and name, then the content.
    pub(in crate::ui::transcript) fn claude(&self, lead: bool, content: AnyElement) -> AnyElement {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(lead.then(|| self.speaker()))
            .child(content)
            .into_any_element()
    }

    fn speaker(&self) -> AnyElement {
        let ui = self.ui;
        let (mark, name) = match self.agent {
            true => (agent_avatar(ui), tr("Subagent").to_string()),
            false => (avatar(self.descriptor, ui), self.descriptor.name.clone()),
        };
        div()
            .h(px(AVATAR))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(mark)
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(name),
            )
            .children(self.speaker_note().map(|note| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(note)
            }))
            .into_any_element()
    }

    /// The model and the effort, on the last turn: they are the session's now, an earlier turn may
    /// have had others.
    fn speaker_note(&self) -> Option<String> {
        if self.agent || !self.last_turn {
            return None;
        }
        let info = &self.model.info;
        let model = reported_model_name(&self.model.models, info.model.as_deref()?).to_string();
        Some(match &info.effort {
            Some(effort) => {
                format!(
                    "{model} · {}",
                    effort_short(effort, &info.available_efforts)
                )
            }
            None => model,
        })
    }

    // --- The timeline ---

    /// A run of steps, a line each; reads and searches in a row share one. A long run folds into
    /// one line once it is over — what failed, runs or waits stays in sight.
    pub(in crate::ui::transcript) fn group(&self, entries: &[Entry], live: bool) -> AnyElement {
        let owner = |entry: &Entry| plugin_of(entry, self.plugin_tools);
        let rows = step_rows(entries, !self.agent, &owner);
        let Some(first) = rows.first() else {
            return div().into_any_element();
        };
        let id = first.lead(entries);
        let timeline = blocks::steps(self.ui);
        if !is_long_run(&rows) {
            let lines = rows.iter().map(|row| self.arriving_row(entries, row, id));
            return timeline.children(lines).into_any_element();
        }
        let open = self.state.group_open(FoldKey::Group(id), live);
        let folding = self.state.folding(FoldKey::Group(id), false).is_some();
        let shown: Vec<&Entry> = rows
            .iter()
            .flat_map(|row| row.entries())
            .map(|index| &entries[*index])
            .collect();
        let head = Step {
            icon: self.step_icon(IconName::Checklist, ToolState::Done),
            title: trn(rows.len(), "{n} step", "{n} steps").into(),
            detail: Some(self.quiet(group_summary(&shown))),
            meta: failures(&shown).map(|failed| {
                div()
                    .text_color(self.ui.error)
                    .child(failed)
                    .into_any_element()
            }),
            open: Some(open),
        };
        let head = blocks::step(("claude-group", id), head, self.ui)
            .on_click(self.toggle_group(FoldKey::Group(id), open));
        let body = (open || folding).then(|| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .children(rows.iter().map(|row| self.arriving_row(entries, row, id)))
                .into_any_element()
        });
        let standing = (!open && !folding).then(|| {
            rows.iter()
                .filter(|row| stands_out(row, entries))
                .map(|row| self.step_row(entries, row))
                .collect::<Vec<_>>()
        });
        timeline
            .child(head)
            .children(self.fold_body(FoldKey::Group(id), open, body))
            .children(standing.into_iter().flatten())
            .into_any_element()
    }

    /// A step that joined the run fades in — not the run's first, which came with it.
    fn arriving_row(&self, entries: &[Entry], row: &StepRow, first: EntryId) -> AnyElement {
        let line = self.step_row(entries, row);
        let lead = &entries[row.entries()[0]];
        match lead.id == first {
            true => line,
            false => self.arriving_step(lead, line),
        }
    }

    /// A step by itself is a timeline of one line.
    pub(in crate::ui::transcript) fn steps(&self, entry: &Entry) -> AnyElement {
        blocks::steps(self.ui)
            .child(self.step_line(entry))
            .into_any_element()
    }

    fn step_row(&self, entries: &[Entry], row: &StepRow) -> AnyElement {
        if let StepRow::One(index) = row {
            return self.step_line(&entries[*index]);
        }
        let id = row.lead(entries);
        let steps: Vec<&Entry> = row.entries().iter().map(|index| &entries[*index]).collect();
        let running = steps.iter().any(|entry| match &entry.kind {
            EntryKind::Tool(tool) => is_running(tool.state),
            _ => false,
        });
        let state = match running {
            true => ToolState::Running,
            false => ToolState::Done,
        };
        let (icon, title) = match row {
            StepRow::Tasks(_) => (
                self.step_icon(IconName::Checklist, state),
                tr("Updated the tasks").to_string(),
            ),
            StepRow::Plugin(_) => self.plugin_row(&steps, state),
            _ => {
                let reads = steps.iter().any(|entry| {
                    matches!(&entry.kind, EntryKind::Tool(tool) if matches!(tool.call, ToolCall::Read { .. }))
                });
                let name = if reads {
                    IconName::File
                } else {
                    IconName::Search
                };
                (self.step_icon(name, state), group_summary(&steps))
            }
        };
        let key = FoldKey::Row(id);
        let open = self.state.group_open(key, false);
        let folding = self.state.folding(key, false).is_some();
        let line = Step {
            icon,
            title: title.into(),
            detail: None,
            meta: None,
            open: Some(open),
        };
        let line = blocks::step(("claude-step-row", id), line, self.ui)
            .on_click(self.toggle_group(key, open));
        let body = (open || folding).then(|| {
            blocks::step_body()
                .mr(px(0.))
                .children(steps.iter().map(|entry| self.step_line(entry)))
                .into_any_element()
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(line)
            .children(self.fold_body(key, open, body))
            .into_any_element()
    }

    /// "FluxGram · 3 steps" with the plugin's icon.
    fn plugin_row(&self, steps: &[&Entry], state: ToolState) -> (AnyElement, String) {
        let calls = steps
            .iter()
            .filter(|entry| matches!(entry.kind, EntryKind::Tool(_)))
            .count();
        let plugin = steps.iter().find_map(|entry| match &entry.kind {
            EntryKind::Tool(tool) => self.plugin_tools.of_step(&tool.name),
            _ => None,
        });
        let icon = match is_running(state) {
            true => self.step_icon(IconName::Plug, state),
            false => source_icon(&plugin_icon(plugin), self.ui.text_muted)
                .size(px(14.))
                .into_any_element(),
        };
        let name = plugin.map_or_else(SharedString::default, |plugin| plugin.plugin_name.clone());
        (icon, plugin_group_title(&name, calls))
    }

    /// One step: its line, what it opens to, and how the user let it go.
    fn step_line(&self, entry: &Entry) -> AnyElement {
        let line = match &entry.kind {
            EntryKind::Thinking {
                text,
                tokens,
                streaming,
                duration,
                ..
            } => self.thinking(entry.id, text, *tokens, *streaming, *duration),
            EntryKind::Tool(tool) if tool.state == ToolState::Denied => {
                self.declined(entry.id, tool)
            }
            EntryKind::Tool(tool) => {
                let line = match &tool.call {
                    ToolCall::Command {
                        command,
                        background,
                        ..
                    } => self.command_step(entry.id, tool, command, *background),
                    _ => self.tool(entry.id, tool),
                };
                match self.allowed(tool) {
                    Some(note) => div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(line)
                        .child(div().ml(px(6.)).py(px(3.)).child(note))
                        .into_any_element(),
                    None => line,
                }
            }
            _ => return div().into_any_element(),
        };
        match self.state.highlighted(entry.id) {
            Some(elapsed) => self.highlight(entry.id, line, elapsed),
            None => line,
        }
    }

    /// The icon of a step in the color of its state; a pulse while it runs.
    fn step_icon(&self, name: IconName, state: ToolState) -> AnyElement {
        match is_running(state) {
            true => pulse("claude-step-pulse", self.ui),
            false => icon(name, tool_color(state, self.ui))
                .size(px(14.))
                .into_any_element(),
        }
    }

    /// The detail of a step in words, cut at the end.
    fn quiet(&self, text: String) -> AnyElement {
        div()
            .min_w_0()
            .truncate()
            .text_color(self.ui.text_muted)
            .child(text)
            .into_any_element()
    }

    /// The detail of a step in code: a command, a pattern.
    fn code_chip(&self, text: AnyElement) -> AnyElement {
        div()
            .min_w_0()
            .truncate()
            .px(px(5.))
            .rounded(px(RADIUS_XS))
            .bg(self.ui.hover)
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_SM))
            .text_color(self.ui.foreground)
            .child(text)
            .into_any_element()
    }

    fn thinking(
        &self,
        id: EntryId,
        text: &str,
        tokens: u64,
        streaming: bool,
        duration: Option<Duration>,
    ) -> AnyElement {
        let ui = self.ui;
        let expandable = !text.trim().is_empty();
        let expanded = expandable && self.state.expanded(id, false);
        let state = match streaming {
            true => ToolState::Running,
            false => ToolState::Done,
        };
        let line = Step {
            icon: self.step_icon(IconName::Bulb, state),
            title: thinking_label(streaming, tokens, duration).into(),
            detail: None,
            meta: None,
            open: expandable.then_some(expanded),
        };
        let line = blocks::step(("claude-thinking", id), line, ui)
            .when(expandable, |line| line.on_click(self.toggle(id, expanded)));
        let folding = expandable && self.state.folding(FoldKey::Entry(id), false).is_some();
        let body = (expanded || folding).then(|| {
            let parsed = self
                .state
                .texts
                .get(&id)
                .map(|parsed| parsed.blocks.clone());
            blocks::step_body()
                .italic()
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.text_muted)
                .child(match parsed {
                    Some(parsed) => markdown::render(&parsed, ui.text_muted, self.theme),
                    None => div().child(text.to_string()).into_any_element(),
                })
                .into_any_element()
        });
        self.with_body(id, line.into_any_element(), expanded, body)
    }

    fn with_body(
        &self,
        id: EntryId,
        line: AnyElement,
        expanded: bool,
        body: Option<AnyElement>,
    ) -> AnyElement {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(line)
            .children(self.fold(id, expanded, body))
            .into_any_element()
    }

    /// A command: what it is, how it ended, its output — open when it failed.
    fn command_step(
        &self,
        id: EntryId,
        tool: &ToolEntry,
        command: &str,
        background: bool,
    ) -> AnyElement {
        let ui = self.ui;
        // In the background the call ends at once and the command goes on as a task: the line
        // shows the task's state.
        let task = (background && tool.state == ToolState::Done)
            .then(|| background_run(self.model, tool))
            .flatten();
        let state = match task {
            Some(BackgroundRun::Running) => ToolState::Running,
            Some(BackgroundRun::Failed) => ToolState::Failed,
            Some(BackgroundRun::Stopped) => ToolState::Interrupted,
            Some(BackgroundRun::Exited(_)) | None => tool.state,
        };
        let exit = match task {
            Some(BackgroundRun::Exited(code)) => Some(code),
            _ => exit_code(tool),
        };
        let failed = state == ToolState::Failed
            || exit.is_some_and(|code| code != 0)
            || tool.result.as_ref().is_some_and(|result| result.is_error);
        let chain = shell_command_chain(command);
        // Marked before the output, as the search counts them (`entry_texts`).
        let chip = self.code_chip(self.marked(id, first_line(command)));
        let body = self
            .command_body(id, tool, command, chain.as_deref())
            .map(|body| blocks::step_body().child(body).into_any_element());
        let expanded = body.is_some() && self.state.expanded(id, failed);
        let end = match (state, exit) {
            (_, Some(code)) if code != 0 => {
                note(&trf("exit {0}", &[&code]), ui.error).into_any_element()
            }
            (ToolState::Done, _) if failed => note(tr("failed"), ui.error).into_any_element(),
            (ToolState::Done, _) => note(&trf("exit {0}", &[&0]), ui.text_muted).into_any_element(),
            (ToolState::Streaming | ToolState::Running, _) => {
                note(tr("in progress"), ui.accent_text).into_any_element()
            }
            _ => state_mark(state, ui).unwrap_or_else(|| div().into_any_element()),
        };
        let meta = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .when(background, |meta| {
                meta.child(note(tr("in the background"), ui.text_muted))
            })
            .child(end);
        let shown_state = if failed { ToolState::Failed } else { state };
        let line = Step {
            icon: self.step_icon(IconName::Terminal, shown_state),
            title: step_title(tool, is_running(state)),
            detail: Some(chip),
            meta: Some(meta.into_any_element()),
            open: body.is_some().then_some(expanded),
        };
        let line = blocks::step(("claude-bash", id), line, ui).when(body.is_some(), |line| {
            line.on_click(self.toggle(id, expanded))
        });
        self.with_body(id, line.into_any_element(), expanded, body)
    }

    /// Any other call: what it did and with what (a file is a link), a note at the end; its
    /// details open under it, an error shows at once.
    pub(in crate::ui::transcript) fn tool(&self, id: EntryId, tool: &ToolEntry) -> AnyElement {
        let ui = self.ui;
        let plugin = self.plugin_tools.of_step(&tool.name);
        let summary = match plugin {
            Some(plugin) => {
                plugin_summary(plugin, self.plugin_tools.output(&tool.tool_use_id).as_ref())
            }
            None => tool_summary(tool, self.root, self.tasks),
        };
        let pictures = tool
            .result
            .as_ref()
            .is_some_and(|result| !result.images.is_empty());
        let details = self
            .details_body(id, tool)
            .map(|body| blocks::step_body().child(body).into_any_element());
        let open_first = pictures;
        let expanded = details.is_some() && self.state.expanded(id, open_first);
        let title = match plugin {
            Some(_) => summary.title.clone(),
            None => step_title(tool, is_running(tool.state)),
        };
        let detail = (!summary.detail.is_empty()).then(|| {
            let text = self.marked(id, summary.detail.clone());
            match tool.call_path() {
                Some(path) => self.path_link(id, path, summary.line, text),
                None if summary.code => self.code_chip(text),
                None => div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.text_muted)
                    .child(text)
                    .into_any_element(),
            }
        });
        let meta = summary.meta.clone().map(|meta| meta.replace('\n', " "));
        let mark = state_mark(tool.state, ui);
        let meta = (meta.is_some() || mark.is_some()).then(|| {
            div()
                .min_w_0()
                .flex()
                .gap(px(6.))
                .children(meta.map(|meta| div().min_w_0().truncate().child(meta)))
                .children(mark)
                .into_any_element()
        });
        let line = Step {
            icon: match plugin.filter(|_| !is_running(tool.state)) {
                Some(plugin) => source_icon(&plugin_icon(Some(plugin)), tool_color(tool.state, ui))
                    .size(px(14.))
                    .into_any_element(),
                None => self.call_icon(tool, summary.icon),
            },
            title,
            detail,
            meta,
            open: details.is_some().then_some(expanded),
        };
        let line = blocks::step(("claude-tool", id), line, ui).when(details.is_some(), |line| {
            line.on_click(self.toggle(id, expanded))
        });
        let error = (tool.state == ToolState::Failed && !expanded)
            .then_some(tool.result.as_ref())
            .flatten()
            .map(|result| first_line(&result.text))
            .filter(|line| !line.is_empty())
            .map(|text| {
                div()
                    .ml(px(27.))
                    .pb(px(4.))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.error)
                    .child(text)
            });
        let line = div().flex().flex_col().child(line).children(error);
        self.with_body(id, line.into_any_element(), expanded, details)
    }

    /// A read file's step has the icon of its type.
    fn call_icon(&self, tool: &ToolEntry, name: IconName) -> AnyElement {
        let source = match &tool.call {
            ToolCall::Read { path, .. } if !is_running(tool.state) => path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| file_icon(name, &self.ui).source),
            _ => None,
        };
        match source {
            Some(source @ IconSource::Asset(_)) => {
                source_icon(&source, tool_color(tool.state, self.ui))
                    .size(px(14.))
                    .into_any_element()
            }
            _ => self.step_icon(name, tool.state),
        }
    }

    /// A file named by a step: a click opens it at `line`.
    pub(in crate::ui::transcript) fn path_link(
        &self,
        id: EntryId,
        path: &Path,
        line: Option<usize>,
        text: AnyElement,
    ) -> AnyElement {
        let ui = self.ui;
        let chat = self.chat.clone();
        let location = Location {
            path: path.to_path_buf(),
            line: line.unwrap_or(0),
            start: 0,
            end: 0,
        };
        div()
            .id(("claude-tool-path", id))
            .min_w_0()
            .truncate()
            .text_color(ui.text_muted)
            .cursor_pointer()
            .hover(move |style| style.text_color(ui.accent_text))
            .child(text)
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let location = location.clone();
                chat.update(cx, |_, cx| cx.emit(AgentChatEvent::OpenLocation(location)))
                    .ok();
            })
            .into_any_element()
    }

    /// Opens or closes a long run or a line of several steps (`open` now).
    fn toggle_group(
        &self,
        key: FoldKey,
        open: bool,
    ) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
        let chat = self.chat.clone();
        move |_, _, cx| {
            chat.update(cx, |chat, cx| {
                let transcript = chat.shown_transcript_mut();
                transcript.opened.insert(key, !open);
                transcript.fold(key, !open, Redraw::Frame);
                transcript.invalidate();
                cx.notify();
            })
            .ok();
        }
    }
}

pub(in crate::ui::transcript) fn is_running(state: ToolState) -> bool {
    matches!(state, ToolState::Streaming | ToolState::Running)
}

/// "2 errors": how many of the steps failed.
fn failures(steps: &[&Entry]) -> Option<String> {
    let failed = steps
        .iter()
        .filter(|entry| {
            matches!(&entry.kind, EntryKind::Tool(tool) if tool.state == ToolState::Failed
                || tool.result.as_ref().is_some_and(|result| result.is_error))
        })
        .count();
    (failed > 0).then(|| trn(failed, "{n} error", "{n} errors"))
}
