use flux_agent::{EntryId, ToolCall};
use gpui::prelude::*;
use gpui::{App, Context, Entity, Window};

use crate::chat::AgentChat;
use crate::composer::{AgentTarget, Composer};
use crate::transcript::{self, TranscriptState};
use crate::ui::agent_view::{AgentView, agent_description, agent_target};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf};

impl AgentChat {
    /// The transcript in sight: the deepest open subagent's, else the session's.
    pub(crate) fn shown_transcript(&self) -> &TranscriptState {
        self.agents
            .last()
            .map_or(&self.transcript, |agent| &agent.transcript)
    }

    pub(crate) fn shown_transcript_mut(&mut self) -> &mut TranscriptState {
        match self.agents.last_mut() {
            Some(agent) => &mut agent.transcript,
            None => &mut self.transcript,
        }
    }

    /// The session's transcript, then each open subagent's.
    pub fn transcripts(&self) -> impl Iterator<Item = &TranscriptState> {
        std::iter::once(&self.transcript).chain(self.agents.iter().map(|agent| &agent.transcript))
    }

    /// The session's transcript, then each open subagent's.
    pub(crate) fn transcripts_mut(&mut self) -> impl Iterator<Item = &mut TranscriptState> {
        std::iter::once(&mut self.transcript)
            .chain(self.agents.iter_mut().map(|agent| &mut agent.transcript))
    }

    /// Returns the transcript matching `scope` (`None` — root session, `Some(tool)` — subagent).
    pub(crate) fn transcript_for_scope_mut(
        &mut self,
        scope: Option<EntryId>,
    ) -> Option<&mut TranscriptState> {
        match scope {
            None => Some(&mut self.transcript),
            Some(tool) => self
                .agents
                .iter_mut()
                .find(|agent| agent.tool == tool)
                .map(|agent| &mut agent.transcript),
        }
    }

    /// The session changed: every list compares its entries again; the search looks again.
    pub(crate) fn invalidate_transcripts(&mut self) {
        for transcript in self.transcripts_mut() {
            transcript.invalidate();
        }
        self.search_stale();
    }

    /// Shows the subagent of the Agent call `tool` on the chat's place (one level deeper when a
    /// subagent is in sight already); the keyboard goes to the chat for Esc.
    pub(crate) fn show_agent(
        &mut self,
        tool: EntryId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = {
            let model = self.session().read(cx).model();
            transcript::find_tool(&model.entries, tool)
                .is_some_and(|call| matches!(call.call, ToolCall::Subagent { .. }))
        };
        if !known || self.agents.last().is_some_and(|agent| agent.tool == tool) {
            return;
        }
        // Opened from the session's card: the levels above it go (a crumb re-opens from there).
        if let Some(level) = self.agents.iter().position(|agent| agent.tool == tool) {
            for mut dropped in self.agents.drain(level + 1..) {
                dropped.transcript.release_images(cx);
            }
        } else {
            let transcript = TranscriptState::scoped(cx.weak_entity(), tool);
            self.agents.push(AgentView { tool, transcript });
        }
        self.after_view_change(window, cx);
    }

    /// [`OpenLatest`](crate::agent_view::OpenLatest): the newest Agent call of the conversation in sight.
    pub(crate) fn open_latest_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let latest = {
            let model = self.session().read(cx).model();
            let entries = transcript::scope_entries(model, self.shown_transcript().scope);
            entries.iter().rev().find_map(|entry| match &entry.kind {
                flux_agent::EntryKind::Tool(tool)
                    if matches!(tool.call, ToolCall::Subagent { .. }) =>
                {
                    Some(entry.id)
                }
                _ => None,
            })
        };
        if let Some(tool) = latest {
            self.show_agent(tool, window, cx);
        }
    }

    /// Esc: one level up — the subagent above, the session's conversation, or the chat of the
    /// session that started this one.
    pub(crate) fn agent_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut popped) = self.agents.pop() else {
            return self.open_parent(cx);
        };
        popped.transcript.release_images(cx);
        self.after_view_change(window, cx);
    }

    /// A crumb: `level` subagents stay open (0 — back to the session).
    pub(in crate::ui::agent_view) fn agent_crumb(
        &mut self,
        level: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if level >= self.agents.len() {
            return;
        }
        for mut dropped in self.agents.drain(level..) {
            dropped.transcript.release_images(cx);
        }
        self.after_view_change(window, cx);
    }

    fn after_view_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown_transcript_mut().invalidate();
        // The search goes on in the conversation now in sight.
        self.search_stale();
        if !self.search_is_open() {
            if self.agents.is_empty() {
                self.focus_composer(window, cx);
            } else if let Some(field) = self.sync_agent_composer(window, cx) {
                field.read(cx).focus(window, cx);
            } else {
                window.focus(&self.focus_handle);
            }
        }
        cx.notify();
    }

    /// The field under the subagent in sight, aimed at it (made the first time).
    pub(crate) fn sync_agent_composer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Composer>> {
        let target = self.agent_target(cx)?;
        let session = self.session().clone();
        let field = self
            .agent_composer
            .get_or_insert_with(|| cx.new(|cx| Composer::without_draft(session, window, cx)))
            .clone();
        field.update(cx, |field, cx| field.set_agent(Some(target), cx));
        Some(field)
    }

    /// Whom the field of the subagent in sight writes to.
    fn agent_target(&self, cx: &App) -> Option<AgentTarget> {
        let current = self.agents.last()?;
        let model = self.session().read(cx).model();
        let tool = transcript::find_tool(&model.entries, current.tool)?;
        Some(agent_target(tool, model.task_id(&tool.tool_use_id)))
    }

    /// Stop on the subagent's card: asked first, its work can't be taken up again.
    pub(in crate::ui::agent_view) fn confirm_stop_agent(
        &mut self,
        tool: EntryId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.session().read(cx);
        let Some(call) = transcript::find_tool(&session.model().entries, tool) else {
            return;
        };
        let agent = session.descriptor().name.clone();
        let answer = Dialog::warning(trf("Stop the agent “{0}”?", &[&agent_description(call)]))
            .message(trf("{0} gets what the agent has done so far.", &[&agent]))
            .primary(tr("Stop"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |chat, cx| {
            if answer.await == Some(0) {
                chat.update(cx, |chat, cx| chat.stop_agent(tool, cx)).ok();
            }
        })
        .detach();
    }

    /// The subagent stops: its task stops (the CLI's `stop_task`); a subagent without a
    /// known task stops with the turn.
    fn stop_agent(&mut self, tool: EntryId, cx: &mut Context<Self>) {
        let session = self.session().clone();
        let task = {
            let model = session.read(cx).model();
            let call = transcript::find_tool(&model.entries, tool);
            // It ended while the question was open: the turn that goes on isn't stopped.
            if !call.is_some_and(transcript::agent_is_running) {
                return;
            }
            call.and_then(|call| model.task_id(&call.tool_use_id))
                .map(str::to_string)
        };
        session.update(cx, |session, cx| match task {
            Some(task) => session.stop_task(task, cx),
            None => session.interrupt(cx),
        });
    }
}
