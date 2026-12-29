use std::sync::Arc;

use flux_agent::{AgentFactory, ModeRole, SavedSession, find_mode_by_role};
use gpui::{App, AppContext, Context, Entity};

use crate::api::AgentStoreEvent;
use crate::history::SessionPlace;
use crate::model::mailbox::{
    EnqueueOutcome, Envelope, MailboxAction, MailboxState, PauseReason, TargetAvailability,
    already_read,
};
use crate::model::store::AgentStore;
use crate::session::{AgentSession, SessionEvent, SubagentPolicy};

impl AgentStore {
    pub(super) fn report_concurrency(&self, cx: &App) {
        use flux_base::telemetry::{
            ConcurrentAgentsBucket::*, EnvironmentUpdate, update_environment,
        };
        let count = self
            .sessions()
            .iter()
            .filter(|s| s.read(cx).model().is_working())
            .take(5)
            .count();
        let bucket = match count {
            0 => return,
            1 => One,
            2 => Two,
            3 | 4 => ThreeToFour,
            _ => FivePlus,
        };
        update_environment(EnvironmentUpdate {
            concurrent_agents_max: Some(bucket),
            ..Default::default()
        });
    }
    pub fn draft_address(session: &Entity<AgentSession>) -> String {
        format!("flux-draft-{}", session.entity_id().as_u64())
    }
    pub fn mailbox_address(session: &Entity<AgentSession>, cx: &App) -> String {
        session
            .read(cx)
            .cli_id()
            .map(str::to_owned)
            .unwrap_or_else(|| Self::draft_address(session))
    }
    fn mailbox_session(&self, id: &str, cx: &App) -> Option<Entity<AgentSession>> {
        self.live_session(id, cx).or_else(|| {
            self.sessions
                .iter()
                .find(|s| {
                    s.read(cx).is_subagent()
                        && s.read(cx).cli_id().is_none()
                        && Self::draft_address(s) == id
                })
                .cloned()
        })
    }

    /// Enqueues `envelope` into `target_session_id`'s mailbox, delivering immediately if the
    /// session is idle in memory, queueing if busy or paused, or loading/resuming quietly first.
    pub fn enqueue_mailbox(
        &mut self,
        target_session_id: &str,
        envelope: Envelope,
        cx: &mut Context<Self>,
    ) -> EnqueueOutcome {
        let availability = self.mailbox_availability(target_session_id, cx);
        let action = self
            .mailboxes
            .enqueue(target_session_id, envelope, availability);
        let outcome = match action {
            MailboxAction::Deliver(envelope) => {
                if let Some(session) = self.mailbox_session(target_session_id, cx) {
                    let envelope = self.mailboxes.batch_replies(target_session_id, envelope);
                    session.update(cx, |s, cx| s.send_mailbox_envelope(envelope, cx));
                    EnqueueOutcome::DeliveredNow
                } else {
                    EnqueueOutcome::TargetUnavailable {
                        reason: format!(
                            "Target session \"{target_session_id}\" is no longer live."
                        ),
                    }
                }
            }
            MailboxAction::Queue { queue_len } => EnqueueOutcome::Queued { queue_len },
            MailboxAction::QueuePaused { queue_len, reason } => {
                EnqueueOutcome::QueuedPaused { queue_len, reason }
            }
            MailboxAction::LoadThenDeliver { queue_len } => {
                if let Some(session) = self.mailbox_session(target_session_id, cx) {
                    self.load_and_deliver_mailbox(target_session_id, session, cx);
                }
                EnqueueOutcome::Queued { queue_len }
            }
            MailboxAction::ResumeThenDeliver { queue_len } => {
                self.resume_and_deliver_mailbox(target_session_id, cx);
                EnqueueOutcome::Queued { queue_len }
            }
            MailboxAction::Unavailable(reason) => EnqueueOutcome::TargetUnavailable { reason },
        };
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        outcome
    }

    /// Manually resumes a paused mailbox, resetting its exchange counter and delivering the next
    /// queued envelope if the session can accept it.
    pub fn resume_mailbox(&mut self, session_id: &str, cx: &mut Context<Self>) -> bool {
        // The child's eleventh task and its parent's eleventh reply share a single
        // human decision. Do not spend a second click or override an explicit Stop.
        if self.mailbox_pause_reason(session_id) == Some(PauseReason::ExchangeLimitReached)
            && let Some(parent) = self.folders.parent_of_session(session_id)
        {
            self.mailboxes.reset_reply_budget(parent);
        }
        let resumed = self.mailboxes.resume_manual(session_id);
        let pumped = self.deliver_mailbox_for(session_id, cx);
        if resumed && !pumped {
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
        resumed || pumped
    }

    /// Read-only view of `session_id`'s mailbox state, if any.
    pub fn mailbox_state(&self, session_id: &str) -> Option<&MailboxState> {
        self.mailboxes.state(session_id)
    }

    /// Number of envelopes currently queued for `session_id`.
    pub fn mailbox_queue_len(&self, session_id: &str) -> usize {
        self.mailboxes.queue_len(session_id)
    }

    pub(crate) fn paused_child(&self, parent: &str) -> Option<&str> {
        self.mailboxes.paused_child(parent)
    }

    /// Active pause reason for `session_id`'s mailbox, if paused.
    pub fn mailbox_pause_reason(&self, session_id: &str) -> Option<PauseReason> {
        self.mailboxes.pause_reason(session_id)
    }

    /// Record the precise page returned by the tool, even if the child is still typing.
    pub fn answer_read(
        &mut self,
        parent: &str,
        child: &str,
        session: &Entity<AgentSession>,
        page: &[serde_json::Value],
        cx: &mut Context<Self>,
    ) {
        if self
            .mailboxes
            .record_page(parent, child, session.read(cx).model(), page)
        {
            self.persist_console(cx);
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
    }

    fn send_reply(&mut self, parent: &str, mut envelope: Envelope, cx: &mut Context<Self>) {
        if self.mailboxes.keep_unread(&mut envelope) {
            self.enqueue_mailbox(parent, envelope, cx);
        }
    }

    /// Drops the answers `session_id` has found by itself while they waited, with a command or in a
    /// file: each would only start a turn about what is already done.
    fn drop_known_answers(&mut self, session_id: &str, cx: &mut Context<Self>) {
        let Some(session) = self.mailbox_session(session_id, cx) else {
            return;
        };
        let entries = &session.read(cx).model().entries;
        let known = |letter: &Envelope| {
            letter
                .answer
                .is_some_and(|_| already_read(entries, &letter.body))
        };
        if self.mailboxes.discard(session_id, known) {
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
    }

    /// Empties queued envelopes for `session_id`.
    pub fn clear_mailbox(&mut self, session_id: &str, cx: &mut Context<Self>) {
        if self.mailboxes.clear(session_id) {
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
    }

    /// Spawns a level-2 subagent session linked to `policy.parent_session_id` without stealing
    /// tab focus from the user. Returns `None` if no matching ready agent is enabled.
    pub fn new_subagent_session(
        &mut self,
        agent_id: Option<&str>,
        mode: Option<ModeRole>,
        policy: SubagentPolicy,
        cx: &mut Context<Self>,
    ) -> Option<Entity<AgentSession>> {
        let factory = self.resolve_ready_factory(agent_id, cx)?;
        let mut options = self.start_options_for(&factory, cx);
        let state = self
            .agent_states
            .get(factory.descriptor().id.as_str())
            .cloned()
            .unwrap_or_default();
        let modes_for_role = if state.modes.is_empty() {
            factory.default_modes()
        } else {
            state.modes.clone()
        };
        let role = mode.unwrap_or(policy.mode_role);
        let found = find_mode_by_role(&modes_for_role, role).or_else(|| {
            matches!(
                role,
                ModeRole::Auto | ModeRole::AcceptEdits | ModeRole::Custom
            )
            .then(|| find_mode_by_role(&modes_for_role, ModeRole::Default))
            .flatten()
        })?;
        options.mode = Some(found.id.clone());
        let parent_id = policy.parent_session_id.clone();
        let plugins = self.plugins.clone();
        let session = cx.new(|cx| {
            let mut s = AgentSession::new_subagent(factory, options, plugins, policy, cx);
            s.set_initial_probe(state.models, state.modes, state.efforts);
            s
        });
        self.track(session.clone(), cx);
        self.register_subagent_session(&session, &parent_id, cx);
        cx.emit(AgentStoreEvent::SessionRestored {
            session: session.clone(),
            place: SessionPlace::Editor,
            active: false,
        });
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        Some(session)
    }

    /// Reacts to a session event for mailbox bookkeeping and reactive parent wakeups.
    ///
    /// Always dispatches follow-up session updates through `cx.defer` to avoid re-entrantly
    /// mutably borrowing the emitting `AgentSession` during `AgentSession::emit`.
    pub(in crate::model::store) fn on_mailbox_session_event(
        &mut self,
        session: &Entity<AgentSession>,
        event: &SessionEvent,
        was_busy: bool,
        cx: &mut Context<Self>,
    ) {
        let session_id = session.read(cx).cli_id().map(str::to_string);
        if session.read(cx).is_subagent()
            && let Some(id) = &session_id
        {
            self.mailboxes.bind_draft(&Self::draft_address(session), id);
        }
        match event {
            SessionEvent::UserSent => {
                if let Some(sid) = session_id {
                    let children = self.folders.children_of(&sid);
                    if self.mailboxes.on_user_message(&sid, &children) {
                        cx.emit(AgentStoreEvent::Changed);
                        for child in children {
                            self.deliver_mailbox_for(&child, cx);
                        }
                    }
                }
            }
            SessionEvent::Interrupted { by_user: true } => {
                if let Some(sid) = session_id
                    && self.mailboxes.pause_by_stop(&sid)
                {
                    cx.emit(AgentStoreEvent::Changed);
                }
            }
            SessionEvent::TurnFinished { .. }
                if session.read(cx).owes_parent_before_user_turn() =>
            {
                Self::reply_to_parent(session, false, cx)
            }
            SessionEvent::Idle => {
                let should_reply = was_busy && session.read(cx).has_pending_parent_reply();
                let has_queued = session_id
                    .as_deref()
                    .is_some_and(|sid| self.mailboxes.queue_len(sid) > 0);
                if !should_reply && !has_queued {
                    return;
                }
                let store = cx.entity().downgrade();
                let session = session.downgrade();
                cx.defer(move |cx| {
                    let reply = if should_reply {
                        session
                            .update(cx, |s, cx| s.reply_after_idle(cx))
                            .ok()
                            .flatten()
                    } else {
                        None
                    };
                    let _ = store.update(cx, |store, cx| {
                        if let Some((parent_id, envelope)) = reply {
                            store.send_reply(&parent_id, envelope, cx);
                        }
                        if let Some(sid) = session_id.as_deref() {
                            store.deliver_mailbox_for(sid, cx);
                        }
                    });
                });
            }
            SessionEvent::Exited | SessionEvent::Unsent(_)
                if session.read(cx).has_pending_parent_reply() =>
            {
                Self::reply_to_parent(session, true, cx)
            }
            _ => {}
        }
    }

    /// Sends `session`'s answer to its parent once the event at hand is over.
    fn reply_to_parent(session: &Entity<AgentSession>, is_error: bool, cx: &mut Context<Self>) {
        let store = cx.entity().downgrade();
        let session = session.downgrade();
        cx.defer(move |cx| {
            let reply = session
                .update(cx, |s, _| s.take_parent_reply(is_error))
                .ok()
                .flatten();
            if let Some((parent_id, envelope)) = reply {
                let _ = store.update(cx, |store, cx| {
                    store.send_reply(&parent_id, envelope, cx);
                });
            }
        });
    }

    /// Pumps the next queued envelope for `session_id` if the session is ready and not paused.
    pub(in crate::model::store) fn deliver_mailbox_for(
        &mut self,
        session_id: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.mailboxes.queue_len(session_id) == 0 {
            return false;
        }
        let availability = self.mailbox_availability(session_id, cx);
        if availability == TargetAvailability::ReadyNow {
            self.drop_known_answers(session_id, cx);
        }
        let Some(action) = self.mailboxes.poll_delivery(session_id, availability) else {
            return false;
        };
        let changed = match action {
            MailboxAction::Deliver(envelope) => {
                if let Some(session) = self.mailbox_session(session_id, cx) {
                    let envelope = self.mailboxes.batch_replies(session_id, envelope);
                    session.update(cx, |s, cx| s.send_mailbox_envelope(envelope, cx));
                    true
                } else {
                    false
                }
            }
            MailboxAction::LoadThenDeliver { .. } => {
                if let Some(session) = self.mailbox_session(session_id, cx) {
                    self.load_and_deliver_mailbox(session_id, session, cx);
                }
                false
            }
            MailboxAction::ResumeThenDeliver { .. } => {
                self.resume_and_deliver_mailbox(session_id, cx);
                false
            }
            MailboxAction::QueuePaused { .. } => true,
            MailboxAction::Queue { .. } | MailboxAction::Unavailable(_) => false,
        };
        if changed {
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
        changed
    }

    fn mailbox_availability(&self, target_session_id: &str, cx: &App) -> TargetAvailability {
        if target_session_id.trim().is_empty() {
            return TargetAvailability::Unavailable("Target session ID is empty.".into());
        }
        if let Some(session) = self.mailbox_session(target_session_id, cx) {
            let s = session.read(cx);
            if matches!(s.launch_status(), Some(("finished", _))) {
                return TargetAvailability::Unavailable(
                    "This subagent's worktree was closed.".into(),
                );
            }
            if let Some((_, Some(reason))) = s.launch_status() {
                return TargetAvailability::Unavailable(reason.to_owned());
            }
            if s.is_flow() {
                return TargetAvailability::Unavailable(
                    "Automation sessions cannot receive mailbox messages.".into(),
                );
            }
            if s.history_failed() {
                return TargetAvailability::Unavailable(
                    "Target session transcript could not be loaded.".into(),
                );
            }
            if s.needs_history_load_for_mailbox() {
                return TargetAvailability::NeedsLoad;
            }
            if s.is_idle_for_mailbox() {
                return TargetAvailability::ReadyNow;
            }
            return TargetAvailability::Busy;
        }
        if self.is_archived(target_session_id) {
            return TargetAvailability::Unavailable(format!(
                "Target session \"{target_session_id}\" is archived."
            ));
        }
        if let Some(saved) = self.find_saved_for_mailbox(target_session_id) {
            return match self.is_saved_agent_available(&saved, cx) {
                Ok(()) => TargetAvailability::NeedsResume,
                Err(reason) => TargetAvailability::Unavailable(reason),
            };
        }
        if self.saved.is_none() && self.root.is_some() {
            if self.is_ready(cx) {
                return TargetAvailability::NeedsResume;
            }
            return TargetAvailability::Unavailable("No coding agent is ready.".into());
        }
        TargetAvailability::Unavailable(format!(
            "Target session \"{target_session_id}\" was not found."
        ))
    }

    pub(crate) fn find_saved_for_mailbox(&self, session_id: &str) -> Option<SavedSession> {
        if self.is_archived(session_id) {
            return None;
        }
        self.placeholders.get(session_id).cloned().or_else(|| {
            self.saved
                .as_deref()
                .and_then(|list| list.iter().find(|saved| saved.id == session_id).cloned())
        })
    }

    fn is_saved_agent_available(&self, saved: &SavedSession, cx: &App) -> Result<(), String> {
        let agent_id = saved.agent_id.as_str();
        let enabled = flux_base::agent_registry::factory(agent_id, cx).is_some()
            && flux_base::agent_registry::agent_settings(agent_id, cx).enabled;
        if !enabled {
            return Err(format!("Agent \"{agent_id}\" is disabled or unavailable."));
        }
        if !self.is_agent_ready(agent_id) {
            return Err(format!("Agent \"{agent_id}\" is not ready."));
        }
        Ok(())
    }

    fn load_and_deliver_mailbox(
        &self,
        session_id: &str,
        session: Entity<AgentSession>,
        cx: &mut Context<Self>,
    ) {
        let loaded = session.update(cx, |s, cx| s.when_loaded(cx));
        let target_id = session_id.to_string();
        cx.spawn(async move |this, cx| {
            if loaded.await.is_err() {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                this.deliver_mailbox_for(&target_id, cx);
            });
        })
        .detach();
    }

    fn resume_and_deliver_mailbox(&mut self, session_id: &str, cx: &mut Context<Self>) {
        if let Some(saved) = self.find_saved_for_mailbox(session_id) {
            if self.is_saved_agent_available(&saved, cx).is_ok()
                && let Some(session) = self.remote_session(None, Some(&saved), None, cx)
            {
                self.load_and_deliver_mailbox(session_id, session, cx);
            }
            return;
        }
        if self.saved.is_some() || self.root.is_none() {
            return;
        }
        let list = self.history(cx);
        let target_id = session_id.to_string();
        cx.spawn(async move |this, cx| {
            let list = list.await;
            let _ = this.update(cx, |this, cx| {
                if this.saved.is_none() {
                    this.placeholders
                        .retain(|id, _| !list.iter().any(|saved| &saved.id == id));
                    this.saved = Some(list);
                }
                if this.live_session(&target_id, cx).is_some() {
                    this.deliver_mailbox_for(&target_id, cx);
                    return;
                }
                if let Some(saved) = this.find_saved_for_mailbox(&target_id)
                    && this.is_saved_agent_available(&saved, cx).is_ok()
                    && let Some(session) = this.remote_session(None, Some(&saved), None, cx)
                {
                    this.load_and_deliver_mailbox(&target_id, session, cx);
                } else if this.mailboxes.remove(&target_id) {
                    cx.emit(AgentStoreEvent::Changed);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::model::store) fn resolve_ready_factory(
        &self,
        agent_id: Option<&str>,
        cx: &App,
    ) -> Option<Arc<dyn AgentFactory>> {
        if let Some(id) = agent_id {
            let factory = flux_base::agent_registry::factory(id, cx)?;
            if !self.is_agent_ready(id)
                || !flux_base::agent_registry::agent_settings(id, cx).enabled
            {
                return None;
            }
            return Some(factory);
        }
        let default = flux_base::agent_registry::default_enabled_factory(cx)?;
        if self.is_agent_ready(default.descriptor().id.as_str()) {
            Some(default)
        } else {
            flux_base::agent_registry::enabled_factories(cx)
                .into_iter()
                .find(|f| self.is_agent_ready(f.descriptor().id.as_str()))
        }
    }
}
