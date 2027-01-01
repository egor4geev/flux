//! The user's word before a tool of Flux itself runs or evaluates something. The agents let such
//! tools through ([`flux_agent::ToolSpec`]: `self_confirm`), so Flux asks, the same way for all of
//! them: a card in the chat, answered there, in the console or from the phone.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use flux_agent::{Answer, Change, EntryKind, ModeRole, Pending, PendingKind, Status, ToolState};
use futures::channel::oneshot;
use gpui::Context;
use serde_json::json;

use crate::api::{ApprovalRefusal, TaintSource, ToolApproval};
use crate::model::cards::{Decision, decision, feedback_of};
use crate::model::session::{AgentSession, HistoryState, WaitingApproval};

/// The suggestion behind "Allow in this session".
fn session_suggestion() -> serde_json::Value {
    json!({ "type": "fluxSession" })
}

/// What is known without a question; none — the user decides.
fn decided(
    approval: &ToolApproval,
    mode: ModeRole,
    taint: Option<&TaintSource>,
    granted: &HashSet<String>,
) -> Option<Result<(), ApprovalRefusal>> {
    if let Some(source) = taint {
        return Some(Err(ApprovalRefusal::Tainted(source.clone())));
    }
    let granted = approval
        .grant
        .as_ref()
        .is_some_and(|grant| granted.contains(&grant.key));
    // Planning changes nothing without a word about it, whatever was allowed before; and what is
    // somebody else's never stops silently.
    let must_ask = approval.stops_something() || mode == ModeRole::Plan;
    match mode {
        ModeRole::DontAsk if must_ask || !granted => Some(Err(ApprovalRefusal::NeverAsks)),
        _ if must_ask => None,
        ModeRole::BypassPermissions => Some(Ok(())),
        _ => granted.then_some(Ok(())),
    }
}

impl AgentSession {
    /// May the tool behind the call `request` act? The answer comes at once when it is known, else
    /// with the user's click. The caller does exactly what `approval` says, or asks again.
    pub fn approve_tool(
        &mut self,
        request: &str,
        approval: ToolApproval,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<Result<(), ApprovalRefusal>> {
        let (answer, answered) = oneshot::channel();
        let asked = WaitingApproval {
            request: request.to_owned(),
            approval,
            answer,
        };
        // Only the first read tells: what was read since is known here.
        match self.history.state == HistoryState::InMemory || self.history.loads > 0 {
            true => self.decide(asked, cx),
            false => {
                self.approvals.before_history.push(asked);
                self.ensure_loaded(cx);
            }
        }
        answered
    }

    /// The conversation of another day has been read: what was asked in the meantime is decided.
    pub(in crate::model::session) fn decide_after_history(&mut self, cx: &mut Context<Self>) {
        for asked in std::mem::take(&mut self.approvals.before_history) {
            self.decide(asked, cx);
        }
    }

    fn decide(&mut self, asked: WaitingApproval, cx: &mut Context<Self>) {
        self.note_text_on_its_way(cx);
        let WaitingApproval {
            request,
            approval,
            answer,
        } = asked;
        let known = match self.is_flow() || self.read_only_child() || self.history_only {
            true => Some(Err(ApprovalRefusal::Unattended)),
            false => decided(
                &approval,
                self.model.info.current_mode_role(),
                self.taint(),
                &self.approvals.granted,
            ),
        };
        match known {
            Some(known) => {
                if let Err(ApprovalRefusal::Tainted(source)) = &known {
                    self.note_blocked(&approval, source.clone(), cx);
                }
                _ = answer.send(known);
            }
            None => self.show_approval(&request, approval, answer, cx),
        }
    }

    /// Flux itself asked: the agent, which goes on as it knows, doesn't tell when the user is waited
    /// for.
    pub(in crate::model::session) fn asks_itself(&self, request: &str) -> bool {
        self.has_remote_photo(request)
            || self.approval(request).is_some()
            || self.plugin_tools.card(request).is_some()
    }

    /// What the card of `request` asks about.
    pub fn approval(&self, request: &str) -> Option<&ToolApproval> {
        let waiting = &self.approvals.waiting;
        let card = waiting.iter().find(|card| card.request == request)?;
        Some(&card.approval)
    }

    /// What the user said about the runs of this conversation, by their steps.
    pub(crate) fn decisions(&self) -> &HashMap<String, Decision> {
        &self.approvals.decided
    }

    fn note_decision(&mut self, request: &str, answer: &Answer) {
        let asked = self.model.pending(request);
        let decided = asked.and_then(|asked| {
            let decision = decision(asked, answer, &self.model.info.cwd)?;
            Some((asked.tool_use_id.clone(), decision))
        });
        self.approvals.decided.extend(decided);
    }

    fn show_approval(
        &mut self,
        request: &str,
        mut approval: ToolApproval,
        answer: oneshot::Sender<Result<(), ApprovalRefusal>>,
        cx: &mut Context<Self>,
    ) {
        if self.model.info.current_mode_role() == ModeRole::Plan {
            approval.grant = None;
        }
        let step = self.step_of_call(request, &approval.tool);
        if let Some(tool) = self.model.tool_mut(&step) {
            tool.state = ToolState::Waiting;
        }
        self.model.pending.push(question(request, step, &approval));
        self.model.status = Status::WaitingForUser;
        self.approvals.waiting.push(WaitingApproval {
            request: request.to_owned(),
            approval,
            answer,
        });
        self.emit(
            vec![
                Change::PendingAdded(request.to_owned()),
                Change::Entries,
                Change::Status,
            ],
            cx,
        );
    }

    /// The step of the conversation behind a call. An agent that doesn't name it calls one tool at a
    /// time: the last one that goes on.
    fn step_of_call(&self, request: &str, tool: &str) -> String {
        if let Some(step) = self.approvals.steps.get(request) {
            return step.clone();
        }
        let going = self.model.entries.iter().rev().find_map(|entry| {
            let EntryKind::Tool(step) = &entry.kind else {
                return None;
            };
            let same = matches!(step.state, ToolState::Running | ToolState::Waiting)
                && flux_agent::mcp::flux_tool(&step.name) == Some(tool);
            same.then(|| step.tool_use_id.clone())
        });
        going.unwrap_or_else(|| request.to_owned())
    }

    /// The agent named the step of its call.
    pub(in crate::model::session) fn note_step(&mut self, request: &str, step: Option<&str>) {
        if let Some(step) = step {
            let steps = &mut self.approvals.steps;
            steps.insert(request.to_owned(), step.to_owned());
        }
    }

    /// The window begins to work on the call `request`. The receiver ends when the agent takes the
    /// call back, or its turn is over.
    pub fn window_call(&mut self, request: &str) -> oneshot::Receiver<()> {
        let (taken_back, ended) = oneshot::channel();
        self.approvals.calls.insert(request.into(), taken_back);
        ended
    }

    pub(in crate::model::session) fn forget_step(&mut self, request: &str) {
        self.approvals.calls.remove(request);
        self.approvals.steps.remove(request);
    }

    pub(in crate::model::session) fn answer_approval(
        &mut self,
        request: &str,
        answer: &Answer,
        cx: &mut Context<Self>,
    ) {
        let waiting = &mut self.approvals.waiting;
        let Some(index) = waiting.iter().position(|card| card.request == request) else {
            return;
        };
        let card = waiting.remove(index);
        self.note_decision(request, answer);
        let word = match answer {
            Answer::Allow { remember } => {
                if !remember.is_empty()
                    && let Some(grant) = card.approval.grant
                {
                    self.approvals.granted.insert(grant.key);
                }
                Ok(())
            }
            Answer::Deny { message, .. } => {
                let words = feedback_of(message).unwrap_or_default().to_owned();
                Err(ApprovalRefusal::Declined(words))
            }
            _ => Err(ApprovalRefusal::Declined(String::new())),
        };
        let changes = self.model.resolve(request, answer);
        self.emit(changes, cx);
        _ = card.answer.send(word);
    }

    /// The question goes: the agent took its call back (`request`), or its turn is over (none — all
    /// of them).
    pub(in crate::model::session) fn withdraw_approvals(
        &mut self,
        request: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let is_gone = |id: &str| request.is_none_or(|request| id == request);
        self.approvals.calls.retain(|id, _| !is_gone(id));
        self.withdraw_questions(request, cx);
    }

    /// The question of a call goes while the call itself lives on: the time for an answer is over,
    /// and a click that comes later allows nothing.
    pub fn withdraw_question(&mut self, request: &str, cx: &mut Context<Self>) {
        self.withdraw_questions(Some(request), cx);
    }

    /// How long the agent waits for one call of a tool, if it gives up at all.
    pub fn tool_call_limit(&self) -> Option<Duration> {
        self.factory.tool_call_limit()
    }

    fn withdraw_questions(&mut self, request: Option<&str>, cx: &mut Context<Self>) {
        let is_gone = |id: &str| request.is_none_or(|request| id == request);
        for asked in (self.approvals.before_history).extract_if(.., |asked| is_gone(&asked.request))
        {
            _ = asked.answer.send(Err(ApprovalRefusal::Withdrawn));
        }
        let waiting = &mut self.approvals.waiting;
        let gone: Vec<_> = waiting
            .extract_if(.., |card| is_gone(&card.request))
            .collect();
        let denied = Answer::Deny {
            message: String::new(),
            interrupt: false,
        };
        let mut changes = Vec::new();
        for card in gone {
            changes.extend(self.model.resolve(&card.request, &denied));
            _ = card.answer.send(Err(ApprovalRefusal::Withdrawn));
        }
        if !changes.is_empty() {
            self.emit(changes, cx);
        }
    }
}

/// The card as the chat, the console and the remote work know it; the rest of it is in
/// [`AgentSession::approval`].
fn question(request: &str, step: String, approval: &ToolApproval) -> Pending {
    let offered = approval.grant.iter().map(|_| session_suggestion());
    Pending {
        id: request.to_owned(),
        tool_use_id: step,
        tool: approval.tool.clone(),
        display_name: approval.subject.clone(),
        description: Some(approval.subject.clone()),
        input: json!({ "command": approval.code }),
        kind: PendingKind::Tool,
        suggestions: offered.collect(),
        permission_options: Vec::new(),
        blocked_path: None,
        reason: None,
        default_to_no: false,
        suppress_always_allow: approval.grant.is_none(),
        from_agent: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ApprovalFact, ApprovalGrant, GrantScope};

    fn launch(stops: bool) -> ToolApproval {
        let stops = stops.then(|| (ApprovalFact::Stops, "Server".to_owned()));
        ToolApproval {
            tool: "debug_launch".into(),
            subject: "Tests".into(),
            code: "cargo test".into(),
            facts: stops.into_iter().collect(),
            grant: Some(ApprovalGrant {
                key: "launch cargo test".into(),
                scope: GrantScope::Command,
            }),
        }
    }

    fn granted() -> HashSet<String> {
        HashSet::from(["launch cargo test".to_owned()])
    }

    #[test]
    fn the_user_is_asked_unless_they_have_said_already() {
        let none = HashSet::new();
        for mode in [
            ModeRole::Default,
            ModeRole::AcceptEdits,
            ModeRole::Auto,
            ModeRole::Custom,
        ] {
            assert_eq!(decided(&launch(false), mode, None, &none), None);
            assert_eq!(
                decided(&launch(false), mode, None, &granted()),
                Some(Ok(()))
            );
        }
        let bypass = ModeRole::BypassPermissions;
        assert_eq!(decided(&launch(false), bypass, None, &none), Some(Ok(())));
        assert_eq!(
            decided(&launch(false), ModeRole::Plan, None, &granted()),
            None
        );
        let refused = Some(Err(ApprovalRefusal::NeverAsks));
        assert_eq!(
            decided(&launch(false), ModeRole::DontAsk, None, &none),
            refused
        );
        assert_eq!(
            decided(&launch(false), ModeRole::DontAsk, None, &granted()),
            Some(Ok(()))
        );
    }

    #[test]
    fn another_command_or_none_to_remember_is_asked_about_again() {
        let mut other = launch(false);
        other.grant.as_mut().unwrap().key = "launch cargo run".into();
        assert_eq!(decided(&other, ModeRole::Default, None, &granted()), None);
        other.grant = None;
        assert_eq!(decided(&other, ModeRole::Default, None, &granted()), None);
    }

    #[test]
    fn nothing_of_the_user_stops_without_a_question() {
        for mode in [ModeRole::Default, ModeRole::BypassPermissions] {
            assert_eq!(decided(&launch(true), mode, None, &granted()), None);
        }
        assert_eq!(
            decided(&launch(true), ModeRole::DontAsk, None, &granted()),
            Some(Err(ApprovalRefusal::NeverAsks))
        );
    }

    #[test]
    fn a_chat_with_text_from_outside_runs_nothing_whatever_was_allowed() {
        let source = TaintSource::Web;
        for mode in [
            ModeRole::Default,
            ModeRole::AcceptEdits,
            ModeRole::Plan,
            ModeRole::Auto,
            ModeRole::DontAsk,
            ModeRole::BypassPermissions,
            ModeRole::Custom,
        ] {
            for tool in [
                "run_execute",
                "test_run",
                "debug_launch",
                "debug_attach",
                "debug_evaluate",
                "debug_set_breakpoint",
            ] {
                let mut approval = launch(false);
                approval.tool = tool.into();
                assert_eq!(
                    decided(&approval, mode, Some(&source), &granted()),
                    Some(Err(ApprovalRefusal::Tainted(source.clone())))
                );
            }
        }
    }

    #[test]
    fn the_card_offers_the_session_only_with_something_to_remember() {
        let mut approval = launch(false);
        let card = question("7", "step".into(), &approval);
        assert_eq!(card.input["command"], "cargo test");
        assert!(!card.suppress_always_allow && card.suggestions.len() == 1);
        approval.grant = None;
        let card = question("7", "step".into(), &approval);
        assert!(card.suppress_always_allow && card.suggestions.is_empty());
    }
}
