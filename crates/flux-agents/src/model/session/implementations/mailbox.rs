use std::time::SystemTime;

use flux_agent::Status;
use gpui::Context;

use crate::api::{SessionEvent, TaintSource};
use crate::model::mailbox::{
    Envelope, EnvelopeKind, TurnInitiator, extract_turn_reply, plain_answer,
    should_reply_to_parent, turn_was_interrupted, user_turn_follows,
};
use crate::model::session::{AgentPrompt, AgentSession, HistoryState, InterruptedBy};

impl AgentSession {
    /// Who initiated the active or most recent turn of this session.
    pub fn turn_initiator(&self) -> &TurnInitiator {
        &self.turn_initiator
    }

    /// True if this session is ready in memory to receive a mailbox envelope immediately.
    pub fn is_idle_for_mailbox(&self) -> bool {
        matches!(
            self.model.status,
            Status::Draft | Status::Idle | Status::Exited { .. }
        ) && self.model.pending.is_empty()
            && self.restart.is_none()
            && !self.region_wait.waiting
            && self.region_wait.inputs.is_empty()
            && self.history.state == HistoryState::InMemory
            && self.launch_status().is_none()
            && !self.history_only
            && !self.is_flow()
    }

    /// True if this live session's saved transcript must finish loading before mailbox delivery.
    pub fn needs_history_load_for_mailbox(&self) -> bool {
        self.history.state != HistoryState::InMemory && !self.history_failed && !self.history_only
    }

    /// The number of the parent's task that is still owed an automatic answer. Whoever puts the
    /// answer off passes it to [`Self::take_parent_reply`]: by then another task may have come.
    pub(crate) fn owed_parent_reply(&self) -> Option<u64> {
        self.pending_parent_reply.then_some(self.mail_number)
    }

    /// The parent's turn is over, and what the user wrote during it waits for a turn of its own: no
    /// idle comes between the two, and that turn's answer isn't for the parent.
    pub(crate) fn owes_parent_before_user_turn(&self) -> bool {
        self.pending_parent_reply && user_turn_follows(&self.model, self.interrupted_by.is_some())
    }

    /// The parent's message is on its way to the agent, or its turn runs.
    fn works_for_parent(&self) -> bool {
        self.pending_parent_reply
            && (self.model.is_working()
                || !self.history.inputs.is_empty()
                || !self.region_wait.inputs.is_empty())
    }

    /// Delivers a mailbox [`Envelope`] into this session, recording its [`TurnInitiator`] so
    /// parent-initiated tasks automatically reply back once the turn ends.
    pub fn send_mailbox_envelope(&mut self, envelope: Envelope, cx: &mut Context<Self>) {
        if self.history_only || self.is_flow() || self.launch_status().is_some() {
            return;
        }
        self.denied_child_tool = None;
        self.retried_child = false;
        self.interrupted_by = None;
        self.mail_number += 1;
        if let Some(name) = &envelope.foreign {
            self.note_foreign_text(TaintSource::Agent(name.clone()), cx);
        }
        match envelope.kind {
            EnvelopeKind::ParentTask | EnvelopeKind::ParentFollowUp => {
                self.turn_initiator = TurnInitiator::Parent {
                    parent_session_id: envelope.from_session_id.clone(),
                };
                self.pending_parent_reply = true;
            }
            EnvelopeKind::SubagentReply => {
                self.turn_initiator = TurnInitiator::SubagentReply {
                    child_session_id: envelope.from_session_id.clone(),
                };
                self.pending_parent_reply = false;
            }
        }
        let (input, prompt) = AgentPrompt::mailbox(envelope);
        self.send_inner_as(input, Some(prompt), cx);
    }

    /// Stops the running turn (Esc), pausing automatic mailbox delivery for this session.
    pub fn interrupt(&mut self, cx: &mut Context<Self>) {
        self.interrupt_by(InterruptedBy::User, cx);
    }

    /// Interrupts the running turn on behalf of a parent agent without pausing this session's
    /// mailbox with `PauseReason::StoppedByUser`.
    pub fn interrupt_from_parent(&mut self, cx: &mut Context<Self>) {
        self.interrupt_by(InterruptedBy::Parent, cx);
    }

    /// Some providers cancel the whole turn when one tool is refused. Keep the read-only
    /// restriction intact and give the child one chance to finish without the refused tool.
    pub(crate) fn reply_after_idle(
        &mut self,
        task: u64,
        cx: &mut Context<Self>,
    ) -> Option<(String, Envelope)> {
        if self.owed_parent_reply() == Some(task)
            && self.interrupted_by.is_none()
            && self.denied_child_tool.is_some()
            && !self.retried_child
            && self.is_idle_for_mailbox()
            && turn_was_interrupted(&self.model)
            && self.read_only_child()
        {
            let parent = should_reply_to_parent(&self.turn_initiator)?.to_owned();
            let body = if self.factory.capabilities().reads_with_shell {
                "The last command was refused: you can only read. Continue the task using only \
                 commands that change nothing. If blocked, report what you could verify."
            } else {
                "The last tool is unavailable in read-only mode. Continue the task using only file \
                 reads and searches. Do not run shell commands. If blocked, report what you could \
                 verify."
            };
            let envelope = Envelope {
                foreign: None,
                from_session_id: parent,
                from_label: "Flux".into(),
                body: body.into(),
                answer: None,
                created_at: SystemTime::now(),
                kind: EnvelopeKind::ParentFollowUp,
            };
            self.retried_child = true;
            self.mail_number += 1;
            self.denied_child_tool = None;
            let (input, prompt) = AgentPrompt::mailbox(envelope);
            self.send_inner_as(input, Some(prompt), cx);
            return None;
        }
        self.take_parent_reply(task, false)
    }

    pub fn refused_child_tool(&self) -> Option<&str> {
        self.denied_child_tool
            .as_deref()
            .filter(|_| turn_was_interrupted(&self.model))
    }

    /// Consumes the pending parent reply (if any) when a parent-initiated turn finishes or exits.
    /// A turn the parent stopped by itself owes nothing: the tool has already answered it. Nor does
    /// one whose `task` was answered before: what is owed now belongs to a later one.
    pub(crate) fn take_parent_reply(
        &mut self,
        task: u64,
        is_error: bool,
    ) -> Option<(String, Envelope)> {
        if self.owed_parent_reply() != Some(task) {
            return None;
        }
        self.pending_parent_reply = false;
        let by = self.interrupted_by.take();
        let parent_id = should_reply_to_parent(&self.turn_initiator)?.to_string();
        if by == Some(InterruptedBy::Parent) && turn_was_interrupted(&self.model) {
            return None;
        }
        let mut body = extract_turn_reply(
            &self.model,
            is_error,
            by == Some(InterruptedBy::User),
            &self.factory.descriptor().name,
        );
        if let Some(tool) = self.refused_child_tool() {
            body = format!("[Read-only tool denied: {tool}]\n{body}");
        }
        let envelope = Envelope {
            foreign: self.taint().map(|_| self.title().to_string()),
            from_session_id: self.cli_id().unwrap_or_default().to_string(),
            from_label: self.title().to_string(),
            answer: plain_answer(&self.model, &body),
            body,
            created_at: SystemTime::now(),
            kind: EnvelopeKind::SubagentReply,
        };
        Some((parent_id, envelope))
    }

    /// The user writes into the chat. A turn of their own stays between them and the agent; written
    /// during the parent's turn, the message takes nothing from the parent: its answer is still owed.
    pub(in crate::model::session) fn note_user_send(&mut self, cx: &mut Context<Self>) {
        if !self.works_for_parent() {
            self.turn_initiator = TurnInitiator::User;
            self.pending_parent_reply = false;
            self.interrupted_by = None;
        }
        cx.emit(SessionEvent::UserSent);
    }
}
