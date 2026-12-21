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
