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
            first
                .replace(false)
                .then(|| crate::model::session::SUBAGENT_CONTEXT.into())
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

    pub(crate) fn saved_subagent(&self) -> Option<crate::model::history::SavedSubagent> {
        let policy = self.subagent_policy()?;
        Some(crate::model::history::SavedSubagent {
            mode: self
                .options
                .mode
                .clone()
                .unwrap_or_else(|| self.model.info.mode.clone()),
            read_only: policy.mode_role == ModeRole::Plan,
            worktree: policy
                .worktree_path
                .as_ref()
                .and_then(|p| p.file_name()?.to_str().map(str::to_owned)),
            closed: matches!(
                self.launch,
                SubagentLaunch::Finished | SubagentLaunch::Closed(_)
            ),
        })
    }

    pub(crate) fn restore_subagent_constraints(
        &mut self,
        saved: Option<&crate::model::history::SavedSubagent>,
        cx: &gpui::App,
    ) -> ModeRole {
        let Some(saved) = saved else {
            // Missing constraints for a known subagent fail closed to read-only Plan mode.
            if let Some(plan) =
                flux_agent::find_mode_by_role(&self.model.info.available_modes, ModeRole::Plan)
            {
                let id = plan.id.clone();
                self.options.mode = Some(id.clone());
                self.model.info.mode = id;
            } else {
                self.launch = SubagentLaunch::Finished;
            }
            return ModeRole::Plan;
        };
        let current_role = self.model.info.current_mode_role();
        match saved.restored_mode(&self.model.info.available_modes, current_role) {
            Ok(Some(mode)) => {
                self.options.mode = Some(mode.clone());
                self.model.info.mode = mode;
            }
            Ok(None) => {}
            Err(fallback) => {
                self.launch = SubagentLaunch::Finished;
                if let Some(mode) = fallback {
                    self.options.mode = Some(mode.clone());
                    self.model.info.mode = mode;
                }
            }
        }
        if saved.closed {
            self.launch = SubagentLaunch::Finished;
        }
        if saved.worktree.is_some() {
            if let Some(path) = saved.isolated_root(flux_base::settings::file_path(cx).as_deref()) {
                self.model.info.cwd = path.clone();
                self.options.cwd = path.clone();
                self.options.additional_dirs.clear();
                if !path.is_dir() {
                    self.launch = SubagentLaunch::Finished;
                }
            } else {
                self.launch = SubagentLaunch::Finished;
            }
        }
        if saved.read_only {
            ModeRole::Plan
        } else {
            self.model.info.current_mode_role()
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
            SubagentLaunch::Finished => Some(("finished", None)),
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

    /// Once the user releases the worktree this chat can no longer run in its old cwd.
    pub fn finish_isolated_session(&mut self, cx: &mut Context<Self>) {
        self.shutdown();
        self.launch = SubagentLaunch::Finished;
        if let SessionOrigin::Subagent(policy) = &mut self.origin {
            policy.worktree_path = None;
        }
        self.model.push_notice(Notice::Info {
            level: "info".into(),
            text: flux_base::i18n::tr("Subagent worktree closed").into(),
        });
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

    pub(in crate::model::session) fn cannot_start_subagent(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.launch_status().is_some() {
            return true;
        }
        if self
            .subagent_policy()
            .and_then(|p| p.worktree_path.as_ref())
            .is_some_and(|path| !path.is_dir())
        {
            self.finish_isolated_session(cx);
            return true;
        }
        false
    }

    pub(in crate::model::session) fn pin_read_only_mode(&mut self) {
        if self.read_only_child()
            && self.model.info.current_mode_role() != ModeRole::Plan
            && let Some(mode) = self.options.mode.as_ref()
        {
            self.model.info.mode = mode.clone();
        }
    }

    pub(in crate::model::session) fn read_only_child(&self) -> bool {
        self.subagent_policy()
            .is_some_and(|p| p.mode_role == ModeRole::Plan)
    }

    pub(in crate::model::session) fn deny_child_write(&mut self, p: &Pending) -> bool {
        if !self.read_only_child()
            || matches!(p.kind, PendingKind::Questions(_))
            || super::permissions::is_pure_read_builtin_tool(&p.tool)
        {
            return false;
        }
        if self.pending_parent_reply {
            self.denied_child_tool = Some(p.tool.clone());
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
