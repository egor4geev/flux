//! Stop that always stops. The agent is asked to end its turn; one that doesn't within
//! [`STOP_WAIT`], or before a second press, loses its process and everything the process started.
//! The conversation stays: the next message starts a process that resumes it.

use std::time::{Duration, Instant};

use flux_agent::session::AgentSender;
use flux_agent::{
    AgentConnection, AgentEvent, Change, Entry, EntryKind, MessageLifecycle, Notice, Status,
    ToolState, TurnSummary, UserInput,
};
use futures::future::{Either, select};
use gpui::{AppContext, AsyncApp, Context, WeakEntity};

use crate::api::{CallEnd, SessionEvent};
use crate::history::now_seconds;
use crate::model::session::{
    AgentPrompt, AgentSession, HeldSend, InterruptedBy, StopPress, Stopping,
};
use crate::services::drafts;
use crate::services::session::kill_with_children;
use flux_base::i18n::tr;
use flux_base::telemetry::{Metric, record};

/// How long an agent has to end its turn after Stop.
const STOP_WAIT: Duration = Duration::from_secs(10);

/// A second press this long after the first one means the first didn't help.
const SECOND_PRESS: Duration = Duration::from_secs(1);

/// How long the next message waits for the ended process to be gone.
const KILL_WAIT: Duration = Duration::from_secs(3);

/// The end of a turn that isn't followed by idle (the agent has a message of its own to go on
/// with): what waited for it goes this much later.
const NEXT_TURN_WAIT: Duration = Duration::from_millis(300);

impl Stopping {
    /// Stop was pressed while a turn was `working` or not.
    pub(in crate::model::session) fn press(&mut self, working: bool, now: Instant) -> StopPress {
        if self.killing {
            return StopPress::Repeat;
        }
        if !working {
            return StopPress::Nothing;
        }
        match self.asked {
            None => {
                self.asked = Some(now);
                StopPress::Ask
            }
            Some(asked) if now.saturating_duration_since(asked) > SECOND_PRESS => StopPress::Force,
            Some(_) => StopPress::Repeat,
        }
    }

    /// The turn is over: nothing is left to end by force.
    fn over(&mut self) {
        if self.asked.take().is_some() {
            self.ended = Some(Instant::now());
        }
        self.wait = None;
    }

    /// The process that goes now goes because of the Stop, though the turn is over already.
    fn just_ended(&self) -> bool {
        self.ended.is_some_and(|at| at.elapsed() < STOP_WAIT)
    }

    /// Messages wait instead of joining the turn that is being stopped.
    fn holds(&self) -> bool {
        self.asked.is_some() || self.killing || !self.held.is_empty()
    }
}

impl AgentSession {
    /// Stops what the chat does: messages that haven't left are taken back, the running turn ends.
    pub(in crate::model::session) fn interrupt_by(
        &mut self,
        by: InterruptedBy,
        cx: &mut Context<Self>,
    ) {
        let (changes, unsent) = self.cancel_waiting(by);
        self.emit(changes, cx);
        let working = self.connection.is_some() && self.model.is_working();
        let press = self.stopping.press(working, Instant::now());
        if matches!(press, StopPress::Ask | StopPress::Nothing) {
            // Of several presses the first decides whether a parent hears about the stop.
            self.interrupted_by = Some(by);
        }
        match press {
            StopPress::Ask => {
                self.ask_to_stop();
                self.stopping.wait = Some(cx.spawn(
                    async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                        cx.background_executor().timer(STOP_WAIT).await;
                        this.update(cx, |this, cx| this.force_stop(cx)).ok();
                    },
                ));
            }
            // The agent may know of work the chat doesn't.
            StopPress::Nothing => self.ask_to_stop(),
            StopPress::Force => self.force_stop(cx),
            StopPress::Repeat => {}
        }
        self.clear_board_question_silent();
        self.end_plugin_calls(None, CallEnd::Interrupted, cx);
        cx.emit(SessionEvent::Interrupted {
            by_user: by == InterruptedBy::User,
        });
        if let Some(unsent) = unsent {
            cx.emit(SessionEvent::Unsent(unsent));
        }
        cx.notify();
    }

    /// Whether Stop has something to stop: a turn, or a sent message on its way to one.
    pub fn can_be_stopped(&self) -> bool {
        self.model.is_working() || self.waits_to_send()
    }

    /// Whether a sent message still waits for the saved conversation or the country check.
    fn waits_to_send(&self) -> bool {
        !self.history.inputs.is_empty() || !self.region_wait.inputs.is_empty()
    }

    fn ask_to_stop(&self) {
        let Some(conn) = &self.connection else {
            return;
        };
        match conn.interrupt() {
            Ok(()) => record(Metric::AgentInterrupt),
            // The process ends in its place when the time is up.
            Err(err) => eprintln!("flux: can't interrupt {}: {err}", self.agent_id().as_str()),
        }
    }

    /// Takes back the messages that wait for the saved conversation, the country check or the end
    /// of the old process: a Stop cancels them, it doesn't put them off. No list — nothing waited.
    fn cancel_waiting(&mut self, by: InterruptedBy) -> (Vec<Change>, Option<Vec<UserInput>>) {
        let mut waiting = std::mem::take(&mut self.history.inputs);
        waiting.append(&mut self.region_wait.inputs);
        if !waiting.is_empty() {
            self.history.start = false;
            self.region_wait.start = false;
        }
        let edited = self.take_edited();
        // An edited message taken back already: the ones written after it are next.
        let held = match (&edited, &self.restart) {
            (None, Some(_)) => self.take_held(),
            _ => Vec::new(),
        };
        if waiting.is_empty() && edited.is_none() && held.is_empty() {
            return (Vec::new(), None);
        }
        let mut changes = Vec::new();
        if edited.is_some() || !held.is_empty() {
            changes.extend([Change::Entries, Change::Queue, Change::Status]);
            if self.model.is_working() {
                // The old process's own events are ignored while it ends: idle comes from here.
                changes.extend(self.model.apply_event(AgentEvent::Idle));
            }
        }
        if by == InterruptedBy::Parent {
            // The tool that stopped the child has answered its parent already.
            self.pending_parent_reply = false;
        }
        waiting.extend(held);
        let mut unsent = of_the_user(waiting);
        unsent.extend(edited);
        (changes, Some(unsent))
    }

    /// Ends the process of a turn that didn't stop, with what the process started.
    fn force_stop(&mut self, cx: &mut Context<Self>) {
        if self.stopping.asked.is_none() {
            return;
        }
        let Some(conn) = self.connection.take() else {
            return self.stopping.over();
        };
        // What is held waits for the process to be gone.
        self.stopping.killing = true;
        self.end_stopped(
            Some(tr(
                "The agent did not respond to Stop. Its process was terminated. Your next message will continue the conversation.",
            )),
            cx,
        );
        self.end_process(conn, cx);
    }

    /// Ends the process with what it started, then sends what waited for that. Its last events don't
    /// matter: the turn is over for the chat.
    pub(in crate::model::session) fn end_process(
        &mut self,
        conn: Box<dyn AgentConnection>,
        cx: &mut Context<Self>,
    ) {
        self._pump = None;
        let look_up = self.unconfirmed_session();
        let looked_up = self.options.session_id.clone();
        let (done, killed) = futures::channel::oneshot::channel();
        cx.background_spawn(async move {
            kill_with_children(conn);
            let _ = done.send(look_up.is_some_and(|saved| saved()));
        })
        .detach();
        self.stopping.killing = true;
        self.stopping.wait = Some(cx.spawn(async move |this, cx| {
            let timeout = cx.background_executor().timer(KILL_WAIT);
            let saved = match select(killed, timeout).await {
                Either::Left((saved, _)) => saved.unwrap_or(false),
                Either::Right(_) => false,
            };
            this.update(cx, |this, cx| {
                // An edit of the first message may have started a new conversation meanwhile.
                this.options.resume |= saved && this.options.session_id == looked_up;
                this.stopping.killing = false;
                match this.restart.is_some() {
                    // A message edited meanwhile: it goes first, the held ones after it.
                    true => this.restart_now(cx),
                    false => {
                        this.send_held(cx);
                        this.deliver_when_idle(cx);
                    }
                }
            })
            .ok();
        }));
    }

    /// An id Flux gave the conversation itself is confirmed by the agent only when its first turn
    /// begins. One stopped before that may be saved or not: a saved one has to be resumed, its id
    /// can't be used for a new conversation.
    fn unconfirmed_session(&self) -> Option<impl FnOnce() -> bool + Send + 'static> {
        let id = self.options.session_id.clone()?;
        if self.options.resume || self.model.info.session_id.is_some() {
            return None;
        }
        let (factory, settings) = (self.factory.clone(), self.options.settings.clone());
        let cwd = self.options.cwd.clone();
        Some(move || factory.load_session(&settings, &cwd, &id).is_ok())
    }

    /// The stopped turn is over and its process is gone, by force (`note` says so) or by itself.
    fn end_stopped(&mut self, note: Option<&str>, cx: &mut Context<Self>) {
        self.stopping.over();
        self.connection = None;
        self.end_plugin_calls(None, CallEnd::Withdrawn, cx);
        let unsent = self.queued_in_process();
        let changes = self.end_turn_in_model(note);
        self.emit(changes, cx);
        if !unsent.is_empty() {
            cx.emit(SessionEvent::Unsent(unsent));
        }
        self.send_held(cx);
    }

    /// The user's messages that waited in the agent's own queue: they go back to the field.
    pub(in crate::model::session) fn queued_in_process(&self) -> Vec<UserInput> {
        let held = |uuid: &Option<String>| {
            self.stopping
                .held
                .iter()
                .any(|send| Some(&send.uuid) == uuid.as_ref())
        };
        let queued = |entry: &Entry| match &entry.kind {
            EntryKind::User(user) if user.queued && user.sender.is_none() && !held(&user.uuid) => {
                Some(UserInput {
                    text: user.text.clone(),
                    images: user.images.clone(),
                    priority: None,
                })
            }
            _ => None,
        };
        self.model.entries.iter().filter_map(queued).collect()
    }

    /// The conversation after a turn whose process ended: stopped, not failed.
    fn end_turn_in_model(&mut self, note: Option<&str>) -> Vec<Change> {
        let duration = match self.model.status {
            Status::Working { since, .. } => since.elapsed(),
            _ => Duration::ZERO,
        };
        let mut changes = Vec::new();
        if !turn_noted_interrupted(&self.model.entries) {
            changes.extend(self.model.apply_event(AgentEvent::Interrupted));
        }
        if let Some(note) = note {
            changes.extend(self.model.push_notice(Notice::Info {
                level: "info".into(),
                text: note.into(),
            }));
        }
        // Background work of the process is gone with it.
        stop_running(&mut self.model.entries);
        changes.extend(
            self.model
                .apply_event(AgentEvent::TurnFinished(TurnSummary {
                    duration,
                    cost_usd: 0.,
                    is_error: true,
                    reason: Some("aborted_tools".into()),
                    errors: Vec::new(),
                    new_lsp_errors: None,
                })),
        );
        changes.push(Change::Idle);
        changes.extend(self.model.apply_event(AgentEvent::Exited {
            code: Some(0),
            stderr: Vec::new(),
        }));
        changes
    }

    /// Whether a turn is being stopped, or what still comes from the process comes after a Stop.
    pub(in crate::model::session) fn stops_or_stopped(&self) -> bool {
        self.stopping.asked.is_some()
            || self.stopping.just_ended()
                // Messages that wait for the end of the turn make the chat look at work.
                && (!self.stopping.held.is_empty() || !self.model.is_working())
    }

    /// Follows the end of a turn that was asked to stop: whatever fails on the way — the turn, the
    /// process — is a stop and not a crash. Returns the event to go on with, if it isn't dealt with.
    pub(in crate::model::session) fn stopped_by(
        &mut self,
        event: AgentEvent,
        cx: &mut Context<Self>,
    ) -> Option<AgentEvent> {
        if self.stopping.asked.is_none() {
            return self.after_stop(event);
        }
        match &event {
            AgentEvent::Exited { code, .. } => {
                eprintln!(
                    "flux: {} exited after Stop: {code:?}",
                    self.agent_id().as_str()
                );
                self.end_stopped(None, cx);
                return None;
            }
            AgentEvent::Idle => self.stopping.over(),
            AgentEvent::TurnFinished(_) => {
                self.stopping.over();
                if !self.stopping.held.is_empty() {
                    self.stopping.wait = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(NEXT_TURN_WAIT).await;
                        this.update(cx, |this, cx| this.send_held(cx)).ok();
                    }));
                }
            }
            _ => {}
        }
        let (event, noted) = calm_end(event, turn_noted_interrupted(&self.model.entries));
        if let Some(noted) = noted {
            let changes = self.model.apply_event(noted);
            self.emit(changes, cx);
        }
        Some(event)
    }

    /// The tail of a stopped turn: its process exits, or its last words come after the exit.
    fn after_stop(&self, event: AgentEvent) -> Option<AgentEvent> {
        if !self.stops_or_stopped() {
            return Some(event);
        }
        match event {
            _ if self.connection.is_none() => None,
            AgentEvent::Exited { .. } => Some(AgentEvent::Exited {
                code: Some(0),
                stderr: Vec::new(),
            }),
            event => Some(event),
        }
    }

    /// The agent didn't take the message: the user gets it back, and a session that isn't working
    /// starts its process anew next time instead of failing again.
    pub(in crate::model::session) fn return_failed_send(
        &mut self,
        input: UserInput,
        by_user: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.model.is_working()
            && let Some(conn) = self.connection.take()
        {
            self._pump = None;
            cx.background_spawn(async move { kill_with_children(conn) })
                .detach();
            let changes = self.model.apply_event(AgentEvent::Exited {
                code: Some(0),
                stderr: Vec::new(),
            });
            self.emit(changes, cx);
        }
        self.give_back(by_user.then_some(input).into_iter().collect(), cx);
    }

    /// The agent didn't take the messages: the user's ones go back to the field. None of the
    /// user's — the parent whose task it was hears of it.
    pub(in crate::model::session) fn give_back(
        &mut self,
        unsent: Vec<UserInput>,
        cx: &mut Context<Self>,
    ) {
        if !self.is_flow_view_only() {
            cx.emit(SessionEvent::Unsent(unsent));
        }
    }

    /// Whether a message written now has to wait: the turn before it is being stopped, or an
    /// edited message waits for the old process to end.
    pub(in crate::model::session) fn holds_sends(&self) -> bool {
        self.stopping.holds() || self.restart.is_some()
    }

    /// Shows the message as queued until [`Self::send_held`].
    pub(in crate::model::session) fn hold(
        &mut self,
        input: UserInput,
        prompt: Option<AgentPrompt>,
    ) -> Vec<Change> {
        let (send, changes) = self.show_waiting(input, prompt);
        self.stopping.held.push(send);
        changes
    }

    /// Puts a message that can't go yet into the chat.
    pub(in crate::model::session) fn show_waiting(
        &mut self,
        input: UserInput,
        prompt: Option<AgentPrompt>,
    ) -> (HeldSend, Vec<Change>) {
        self.stopping.last_held += 1;
        let uuid = format!("flux-held-{}", self.stopping.last_held);
        // There will be no turn left to cut into.
        let input = UserInput {
            priority: None,
            ..input
        };
        let sender = prompt.as_ref().and_then(|prompt| prompt.sender.clone());
        let changes = self
            .model
            .push_user_from(Some(uuid.clone()), &input, sender);
        let send = HeldSend {
            uuid,
            input,
            prompt,
        };
        (send, changes)
    }

    /// Sends the messages that waited for the stopped turn, once nothing is in their way.
    pub(in crate::model::session) fn send_held(&mut self, cx: &mut Context<Self>) {
        if self.stopping.asked.is_some() || self.stopping.killing || self.restart.is_some() {
            return;
        }
        let held = self.take_held();
        if !held.is_empty() {
            self.start_and_send(held, cx);
            self.emit(vec![Change::Queue, Change::Status], cx);
        }
    }

    /// Takes the held messages out of the chat too: each comes back as it is sent.
    pub(in crate::model::session) fn take_held(&mut self) -> Vec<(UserInput, Option<AgentPrompt>)> {
        let held = std::mem::take(&mut self.stopping.held);
        if held.is_empty() {
            return Vec::new();
        }
        if !self.stopping.killing {
            self.stopping.wait = None;
        }
        self.take_out(&held);
        if self.connection.is_none() && self.model.is_working() {
            // Only the messages made it look so.
            self.model.status = Status::Exited { code: Some(0) };
        }
        held.into_iter().map(|it| (it.input, it.prompt)).collect()
    }

    /// Takes messages that haven't gone out of the chat.
    pub(in crate::model::session) fn take_out(&mut self, sends: &[HeldSend]) {
        self.model.entries.retain(|entry| {
            !matches!(&entry.kind, EntryKind::User(user)
                if sends.iter().any(|send| Some(&send.uuid) == user.uuid.as_ref()))
        });
    }

    /// Forgets the Stop under way (the session closes, is blocked or restarts) and returns the
    /// user's messages that waited for its end. A process being ended is still waited for.
    pub(in crate::model::session) fn drop_held(&mut self) -> Vec<UserInput> {
        let held = self.take_held();
        self.stopping.asked = None;
        self.stopping.ended = None;
        if !self.stopping.killing {
            self.stopping.wait = None;
        }
        of_the_user(held)
    }

    /// The conversation goes on in the agent's own CLI: its process ends here, and the messages
    /// that waited go back to the field, or to its draft when no chat shows it.
    pub fn hand_over(&mut self, cx: &mut Context<Self>) {
        let (changes, unsent) = self.take_unsent();
        self.emit(changes, cx);
        if !unsent.is_empty() {
            self.keep_as_draft(unsent.clone());
            cx.emit(SessionEvent::Unsent(unsent));
        }
        self.shutdown();
        cx.notify();
    }

    /// Takes back every message that hasn't gone, whatever it waits for, in the order they would
    /// have gone; nothing starts here any more.
    fn take_unsent(&mut self) -> (Vec<Change>, Vec<UserInput>) {
        let (changes, waiting) = self.cancel_waiting(InterruptedBy::User);
        self.restart = None;
        let mut unsent = waiting.unwrap_or_default();
        unsent.extend(self.drop_held());
        (changes, unsent)
    }

    /// The chat closes before its held messages went: they wait in its field, in front of what is
    /// typed there.
    fn keep_as_draft(&self, held: Vec<UserInput>) {
        let Some(id) = self
            .cli_id()
            .filter(|_| !self.is_flow() && !self.is_private())
        else {
            return;
        };
        let texts: Vec<String> = held.into_iter().map(|input| input.text).collect();
        if texts.is_empty() {
            return;
        }
        let root = self.model.info.cwd.to_string_lossy().into_owned();
        drafts::change(|book| book.keep_before(&root, id, texts, now_seconds()));
    }

    /// Cancels a queued message by its uuid.
    pub fn cancel_queued(&mut self, uuid: &str, cx: &mut Context<Self>) {
        let before = self.stopping.held.len();
        self.stopping.held.retain(|send| send.uuid != uuid);
        if self.stopping.held.len() != before {
            let changes = self.model.apply_event(AgentEvent::UserLifecycle {
                uuid: uuid.to_owned(),
                state: MessageLifecycle::Cancelled,
            });
            return self.emit(changes, cx);
        }
        if let Some(conn) = &self.connection {
            let _ = conn.cancel_queued(uuid);
        }
    }

    /// Ends the backend process (the window closes, the session closes).
    pub fn shutdown(&mut self) {
        let mut waiting: Vec<UserInput> = self.drop_edit().into_iter().collect();
        waiting.extend(self.drop_held());
        self.keep_as_draft(waiting);
        for run in self.shells.values() {
            if let Some(process) = &run.process {
                process.stop();
            }
        }
        self.shells.clear();
        self.held.clear();
        self.shell_ticker = None;
        if let Some(conn) = self.connection.take() {
            conn.close();
            self.model.apply_event(AgentEvent::Exited {
                code: Some(0),
                stderr: Vec::new(),
            });
        }
        self._pump = None;
    }
}

/// The messages to give back to the user. A parent's task isn't theirs to send again: its answer
/// goes to the parent.
pub(in crate::model::session) fn of_the_user(
    mut waiting: Vec<(UserInput, Option<AgentPrompt>)>,
) -> Vec<UserInput> {
    waiting.retain(|(_, prompt)| {
        !matches!(
            prompt.as_ref().and_then(|prompt| prompt.sender.as_ref()),
            Some(AgentSender::Parent(_))
        )
    });
    AgentPrompt::unsent(waiting)
}

/// An agent that dies of a Stop reports a failed turn before it exits: the turn was stopped. The
/// second event, if any, goes first: the interruption, unless the agent `noted` it.
fn calm_end(event: AgentEvent, noted: bool) -> (AgentEvent, Option<AgentEvent>) {
    match event {
        AgentEvent::TurnFinished(turn)
            if turn.is_error
                && !turn
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.starts_with("aborted")) =>
        {
            let turn = TurnSummary {
                reason: Some("aborted_tools".into()),
                errors: Vec::new(),
                ..turn
            };
            let interrupted = (!noted).then_some(AgentEvent::Interrupted);
            (AgentEvent::TurnFinished(turn), interrupted)
        }
        event => (event, None),
    }
}

/// The agent noted the interruption of the running turn before it hung.
fn turn_noted_interrupted(entries: &[Entry]) -> bool {
    entries
        .iter()
        .rev()
        .take_while(|entry| match &entry.kind {
            EntryKind::TurnEnd(_) => false,
            EntryKind::User(user) => user.queued || user.cancelled,
            _ => true,
        })
        .any(|entry| matches!(entry.kind, EntryKind::Notice(Notice::Interrupted)))
}

/// Marks every unfinished action stopped, background ones and those of subagents too.
fn stop_running(entries: &mut [Entry]) {
    for entry in entries {
        if let EntryKind::Tool(tool) = &mut entry.kind {
            if matches!(
                tool.state,
                ToolState::Streaming | ToolState::Waiting | ToolState::Running
            ) {
                tool.state = ToolState::Interrupted;
            }
            stop_running(&mut tool.children);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use flux_agent::{TaskProgress, ToolCall};

    use super::*;
    use crate::model::mailbox::TurnInitiator;
    use crate::model::session::{HistoryState, Restart};

    fn session() -> AgentSession {
        let factory = Arc::new(flux_codex::CodexFactory::new());
        AgentSession::idle(factory, Default::default(), None, true)
    }

    fn input(text: &str) -> UserInput {
        UserInput {
            text: text.into(),
            ..Default::default()
        }
    }

    /// An edited message waits for the old process to end.
    fn edit(session: &mut AgentSession) {
        let (edited, _) = session.show_waiting(input("edited"), None);
        session.restart = Some(Restart {
            resume_at: Some("cut".into()),
            input: Some(edited),
            wait: None,
        });
    }

    fn start_tool(session: &mut AgentSession, id: &str) {
        session.model.apply_event(AgentEvent::ToolStart {
            tool_use_id: id.into(),
            name: "Bash".into(),
            input: serde_json::json!({ "command": "sleep 60" }),
            call: ToolCall::Other {
                title: "Bash".into(),
            },
            state: ToolState::Running,
            activity_label: None,
            parent: None,
        });
    }

    fn notices(session: &AgentSession) -> Vec<&Notice> {
        let notice = |entry| match entry {
            &Entry {
                kind: EntryKind::Notice(ref notice),
                ..
            } => Some(notice),
            _ => None,
        };
        session.model.entries.iter().filter_map(notice).collect()
    }

    #[test]
    fn a_second_press_forces_only_after_a_second() {
        let (mut stopping, start) = (Stopping::default(), Instant::now());
        let at = |millis| start + Duration::from_millis(millis);
        assert_eq!(stopping.press(false, at(0)), StopPress::Nothing);
        assert_eq!(stopping.press(true, at(0)), StopPress::Ask);
        assert_eq!(stopping.press(true, at(300)), StopPress::Repeat);
        assert_eq!(stopping.press(true, at(1000)), StopPress::Repeat);
        assert_eq!(stopping.press(true, at(1001)), StopPress::Force);
        // The turn ended in time: the next one starts from the beginning.
        stopping.over();
        assert_eq!(stopping.press(true, at(5000)), StopPress::Ask);
        // While the process is being ended there is nothing more to do.
        stopping.over();
        stopping.killing = true;
        assert_eq!(stopping.press(true, at(9000)), StopPress::Repeat);
    }

    #[test]
    fn a_forced_stop_reads_as_a_stop_and_not_as_a_crash() {
        let mut session = session();
        session.model.push_user(Some("1".into()), &input("go"));
        start_tool(&mut session, "foreground");
        start_tool(&mut session, "background");
        session.model.tool_mut("background").unwrap().task = Some(TaskProgress {
            background: true,
            ..Default::default()
        });
        let changes = session.end_turn_in_model(Some("note"));
        for id in ["foreground", "background"] {
            assert_eq!(
                session.model.tool(id).unwrap().state,
                ToolState::Interrupted
            );
        }
        assert_eq!(session.model.status, Status::Exited { code: Some(0) });
        let info = Notice::Info {
            level: "info".into(),
            text: "note".into(),
        };
        assert_eq!(notices(&session), [&Notice::Interrupted, &info]);
        assert!(crate::model::status::turn_stopped(&session.model.entries));
        assert!(!crate::model::status::turn_failed(&session.model.entries));
        assert!(changes.contains(&Change::Idle) && changes.contains(&Change::Exited));
    }

    #[test]
    fn an_interruption_the_agent_noted_is_not_noted_twice() {
        let mut session = session();
        session.model.push_user(Some("1".into()), &input("go"));
        session.model.apply_event(AgentEvent::Interrupted);
        session.hold(input("next"), None);
        session.end_turn_in_model(None);
        assert_eq!(notices(&session), [&Notice::Interrupted]);
    }

    #[test]
    fn a_message_written_after_stop_waits_and_leaves_the_queue_whole() {
        let mut session = session();
        session.model.push_user(Some("1".into()), &input("go"));
        session
            .model
            .push_user(Some("2".into()), &input("queued before"));
        session.stopping.press(true, Instant::now());
        assert!(session.holds_sends());
        session.hold(
            UserInput {
                priority: Some(flux_agent::Priority::Now),
                ..input("after stop")
            },
            None,
        );
        // Only what the process had in its queue goes back to the field.
        let texts = |inputs: Vec<UserInput>| -> Vec<String> {
            inputs.into_iter().map(|input| input.text).collect()
        };
        assert_eq!(texts(session.queued_in_process()), ["queued before"]);
        session.stopping.over();
        // Still in order while something is held.
        assert!(session.holds_sends());
        let held = session.take_held();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].0.priority, None);
        assert!(!session.holds_sends());
        let shown = |entry: &Entry| matches!(&entry.kind, EntryKind::User(user) if user.text == "after stop");
        assert!(!session.model.entries.iter().any(shown));
    }

    #[test]
    fn stop_takes_back_what_waits_for_the_history_and_the_country_check() {
        let mut session = session();
        session.history.state = HistoryState::Reading;
        session.history.start = true;
        session.history.inputs.push((input("one"), None));
        session.region_wait.start = true;
        session.region_wait.inputs.push((input("two"), None));
        let (_, unsent) = session.cancel_waiting(InterruptedBy::User);
        assert_eq!(unsent, Some(vec![input("one"), input("two")]));
        let after = session.history.finish_read();
        assert!(after.inputs.is_empty() && !after.start);
        assert!(session.region_wait.inputs.is_empty() && !session.region_wait.start);
        // Nothing waits any more.
        assert_eq!(session.cancel_waiting(InterruptedBy::User).1, None);
    }

    #[test]
    fn stop_takes_back_an_edited_message_waiting_for_the_old_process() {
        let mut session = session();
        session.model.push_user(Some("1".into()), &input("go"));
        edit(&mut session);
        let stop = |session: &mut AgentSession, text: &str| {
            let (changes, unsent) = session.cancel_waiting(InterruptedBy::User);
            assert_eq!(unsent, Some(vec![input(text)]));
            // No turn is left to be asked to end: nothing would answer.
            assert!(changes.contains(&Change::Status) && !session.model.is_working());
        };
        stop(&mut session, "edited");
        session.hold(input("written since"), None);
        stop(&mut session, "written since");
        assert_eq!(session.model.entries.len(), 1);
        // The cut of the conversation stays, and a message written now waits for it.
        assert!(session.restart.as_ref().unwrap().resume_at.is_some());
        assert!(session.holds_sends());
    }

    #[test]
    fn a_conversation_going_to_the_terminal_leaves_nothing_behind() {
        let mut session = session();
        session.model.push_user(Some("1".into()), &input("go"));
        edit(&mut session);
        session.hold(input("after it"), None);
        let (_, unsent) = session.take_unsent();
        assert_eq!(unsent, [input("edited"), input("after it")]);
        // The old process has no one to start after it, and the next message waits for nothing.
        assert!(session.restart.is_none() && !session.holds_sends());
    }

    #[test]
    fn a_conversation_that_cannot_be_read_is_not_replaced() {
        let mut session = session();
        assert!(session.may_be_unsaved());
        session.history_failed = true;
        assert!(!session.may_be_unsaved());
        // Ended in its first turn before the agent had saved anything, and Flux was started again.
        session.nothing_saved = true;
        assert!(session.may_be_unsaved());
    }

    #[test]
    fn a_parents_waiting_task_is_not_put_into_the_users_field() {
        let waiting = |by| {
            let mut session = session();
            session.pending_parent_reply = true;
            session.region_wait.inputs.push((
                input("task"),
                Some(AgentPrompt {
                    text: "task".into(),
                    sender: Some(AgentSender::Parent("Main".into())),
                }),
            ));
            let (_, unsent) = session.cancel_waiting(by);
            assert_eq!(unsent, Some(Vec::new()));
            session.pending_parent_reply
        };
        // Stopped by the user, the child still owes its parent an answer.
        assert!(waiting(InterruptedBy::User));
        assert!(!waiting(InterruptedBy::Parent));
    }

    #[test]
    fn a_child_stopped_by_force_answers_its_parent_once() {
        let reply = |by| {
            let mut session = session();
            session.model.push_user(Some("1".into()), &input("task"));
            owe(&mut session);
            session.interrupted_by = Some(by);
            session.end_turn_in_model(Some("note"));
            let task = session.owed_parent_reply().unwrap();
            let first = session.take_parent_reply(task, false);
            assert!(session.take_parent_reply(task, true).is_none());
            first.map(|(_, envelope)| envelope.body)
        };
        let stopped = Some("[Interrupted before completion]".to_string());
        assert_eq!(reply(InterruptedBy::User), stopped);
        // The parent's own tool has told it.
        assert_eq!(reply(InterruptedBy::Parent), None);
    }

    /// A task of the parent is given, as `send_mailbox_envelope` does it.
    fn owe(session: &mut AgentSession) {
        session.interrupted_by = None;
        session.mail_number += 1;
        session.pending_parent_reply = true;
        session.turn_initiator = TurnInitiator::Parent {
            parent_session_id: "parent".into(),
        };
    }

    #[test]
    fn an_answer_put_off_for_one_task_does_not_answer_the_next() {
        for by in [InterruptedBy::Parent, InterruptedBy::User] {
            let mut session = session();
            session.model.push_user(Some("1".into()), &input("first"));
            owe(&mut session);
            session.interrupted_by = Some(by);
            session.end_turn_in_model(Some("note"));
            // Idle, Unsent and Exited come at once: each puts the answer to the first task off.
            let first = session.owed_parent_reply().unwrap();
            session.take_parent_reply(first, false);
            owe(&mut session);
            session.model.push_user(Some("2".into()), &input("second"));
            assert!(session.take_parent_reply(first, true).is_none());
            let second = session.owed_parent_reply().expect("the second is owed");
            session
                .model
                .apply_event(AgentEvent::TextDelta("Done".into()));
            session.model.apply_event(AgentEvent::Idle);
            let (_, answer) = session.take_parent_reply(second, false).unwrap();
            assert_eq!(answer.body, "Done");
        }
    }

    fn failed_turn() -> AgentEvent {
        AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::ZERO,
            cost_usd: 0.,
            is_error: true,
            reason: Some("error".into()),
            errors: vec!["ACP process closed before finishing the turn".into()],
            new_lsp_errors: None,
        })
    }

    #[test]
    fn a_turn_that_fails_after_stop_reads_as_stopped() {
        let mut session = session();
        session.model.push_user(Some("1".into()), &input("go"));
        let (event, first) = calm_end(failed_turn(), false);
        session.model.apply_event(first.unwrap());
        session.model.apply_event(event);
        assert_eq!(notices(&session), [&Notice::Interrupted]);
        assert!(crate::model::status::turn_stopped(&session.model.entries));
        assert!(!crate::model::status::turn_failed(&session.model.entries));
        assert!(calm_end(failed_turn(), true).1.is_none());
    }

    #[test]
    fn the_exit_that_follows_a_stopped_turn_is_not_a_crash() {
        let exit = || AgentEvent::Exited {
            code: Some(1),
            stderr: vec!["killed".into()],
        };
        let mut session = session();
        // Without a Stop it is.
        assert!(matches!(
            session.after_stop(exit()),
            Some(AgentEvent::Exited { code: Some(1), .. })
        ));
        session.stopping.press(true, Instant::now());
        session.stopping.over();
        assert!(session.stops_or_stopped());
        // The exit came first: the end of the turn that follows says nothing new.
        assert!(session.connection.is_none());
        assert!(session.after_stop(failed_turn()).is_none());
        // The next message closes the matter.
        session.stopping.ended = None;
        assert!(session.after_stop(failed_turn()).is_some());
    }

    #[test]
    fn an_edit_gives_held_messages_back_and_still_waits_for_the_old_process() {
        let mut session = session();
        session.stopping.killing = true;
        session.hold(input("after stop"), None);
        let task = AgentPrompt {
            text: "task".into(),
            sender: Some(AgentSender::Parent("Main".into())),
        };
        session.hold(input("task"), Some(task));
        assert_eq!(session.drop_held(), [input("after stop")]);
        assert!(session.stopping.killing && session.holds_sends());
    }
}
