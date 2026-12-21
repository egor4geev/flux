use std::rc::Rc;
use std::sync::Arc;

use flux_agent::{AgentFactory, SessionStartOptions};
use gpui::{Context, EntityId};

use crate::api::AgentPluginHost;
use crate::model::session::{AgentSession, SessionOrigin, SubagentPolicy};

impl AgentSession {
    /// Creates a level-2 subagent session (`SessionOrigin::Subagent`) linked to a parent agent.
    pub fn new_subagent(
        factory: Arc<dyn AgentFactory>,
        mut options: SessionStartOptions,
        plugins: Option<Rc<dyn AgentPluginHost>>,
        policy: SubagentPolicy,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Some(worktree) = &policy.worktree_path {
            options.cwd = worktree.clone();
        }
        let mut session = Self::new(factory, options, plugins, cx);
        session.origin = SessionOrigin::Subagent(policy);
        let first = std::cell::Cell::new(true);
        session.hidden_context = Some(Rc::new(move |_| {
            first.replace(false).then(||"You are a level-2 subagent. Do not spawn or manage other agents. Flux automatically delivers the final answer to each parent task back to your parent.".into())
        }));
        session
    }

    pub fn is_subagent(&self) -> bool {
        matches!(self.origin, SessionOrigin::Subagent(_))
    }

    pub fn subagent_policy(&self) -> Option<&SubagentPolicy> {
        match &self.origin {
            SessionOrigin::Subagent(policy) => Some(policy),
            _ => None,
        }
    }

    pub fn set_subagent_policy(&mut self, policy: SubagentPolicy) {
        self.origin = SessionOrigin::Subagent(policy);
    }

    pub fn parent_session_id(&self) -> Option<&str> {
        self.subagent_policy()
            .map(|policy| policy.parent_session_id.as_str())
    }

    pub fn parent_entity_id(&self) -> Option<EntityId> {
        self.subagent_policy()
            .and_then(|policy| policy.parent_entity_id)
    }
}

use crate::model::session::SubagentLaunch;
use flux_agent::{Answer, ModeRole, Notice, Pending, PendingKind};
use std::path::PathBuf;

impl AgentSession {
    pub(in crate::model::session) fn reject_reserved_input(
        &self,
        input: &flux_agent::UserInput,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.launch_status().is_none() {
            return false;
        }
        cx.emit(crate::api::SessionEvent::Unsent(vec![input.clone()]));
        true
    }

    pub fn reserve_subagent(&mut self, confirm: bool) {
        self.launch = if confirm {
            SubagentLaunch::AwaitingApproval
        } else {
            SubagentLaunch::Preparing
        };
    }

    pub fn launch_status(&self) -> Option<(&'static str, Option<&str>)> {
        match &self.launch {
            SubagentLaunch::AwaitingApproval => Some(("waiting_permission", None)),
            SubagentLaunch::Preparing => Some(("working", None)),
            SubagentLaunch::Closed(error) => Some(("failed", Some(error))),
            SubagentLaunch::Ready => None,
        }
    }

    pub fn activate_subagent(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if let SessionOrigin::Subagent(policy) = &mut self.origin
            && let Some(path) = path
        {
            policy.worktree_path = Some(path.clone());
            self.options.cwd = path.clone();
            self.model.info.cwd = path;
            self.options.additional_dirs.clear();
        }
        self.launch = SubagentLaunch::Ready;
        cx.emit(crate::api::SessionEvent::Changed);
        cx.notify();
    }

    pub fn close_subagent_launch(&mut self, error: String, cx: &mut Context<Self>) {
        self.shutdown();
        self.launch = SubagentLaunch::Closed(error.clone());
        self.model.push_notice(Notice::Error {
            kind: "subagent".into(),
            text: error,
        });
        cx.emit(crate::api::SessionEvent::Changed);
        cx.notify();
    }

    pub(in crate::model::session) fn read_only_child(&self) -> bool {
        self.subagent_policy()
            .is_some_and(|p| p.mode_role == ModeRole::Plan)
    }

    pub(in crate::model::session) fn deny_child_write(&self, p: &Pending) -> bool {
        if !self.read_only_child()
            || matches!(p.kind, PendingKind::Questions(_))
            || super::permissions::is_pure_read_builtin_tool(&p.tool)
        {
            return false;
        }
        if let Some(conn) = &self.connection {
            let _ = conn.answer(
                &p.id,
                Answer::Deny {
                    message: "This subagent is read-only.".into(),
                    interrupt: false,
                },
            );
        }
        true
    }
}
