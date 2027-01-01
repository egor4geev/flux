use crate::model::session::{Activity, Answer, ToolState};

impl Answer {
    /// What becomes of the asked step, and what the agent does next. What was refused doesn't run:
    /// the agent thinks what to do instead.
    pub(super) fn leads_to(&self, name: String) -> (ToolState, Activity) {
        match self {
            Answer::Deny { .. } | Answer::KeepPlanning(_) => {
                (ToolState::Denied, Activity::Requesting)
            }
            _ => (ToolState::Running, Activity::Tool(name)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::Value;

    use super::*;
    use crate::model::session::{Pending, PendingKind, Session, Status};
    use crate::{AgentEvent, AgentId};

    /// What the agent is said to do after this answer to its only question.
    fn after(answer: &Answer) -> Activity {
        let mut session = Session::new(AgentId::from("claude"), PathBuf::from("/p"));
        session.apply_event(AgentEvent::PendingRequest(Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: "debug_launch".into(),
            display_name: "Parser tests".into(),
            description: None,
            input: Value::Null,
            kind: PendingKind::Tool,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        }));
        session.resolve("r1", answer);
        match session.status {
            Status::Working { activity, .. } => activity,
            other => panic!("the turn goes on after an answer: {other:?}"),
        }
    }

    #[test]
    fn a_refused_step_is_not_said_to_run() {
        let refused = Answer::Deny {
            message: String::new(),
            interrupt: false,
        };
        assert_eq!(after(&refused), Activity::Requesting);
        let allowed = Answer::Allow {
            remember: Vec::new(),
        };
        assert_eq!(after(&allowed), Activity::Tool("Parser tests".into()));
    }
}
