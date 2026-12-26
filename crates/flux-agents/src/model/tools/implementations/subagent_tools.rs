use crate::model::session::SessionOrigin;
use flux_agent::{EntryKind, ModeRole, Notice, PendingKind, Session, Status, ToolSpec};
use serde_json::{Value, json};
use std::path::Path;

pub(crate) const NAMES: [&str; 6] = [
    "spawn_agent",
    "send_agent_message",
    "list_subagents",
    "get_agent_status",
    "read_agent_messages",
    "interrupt_agent",
];

pub fn is_subagent_tool(name: &str) -> bool {
    NAMES.contains(&name)
}

pub(crate) fn specs_for(origin: &SessionOrigin) -> Vec<ToolSpec> {
    if matches!(origin, SessionOrigin::Flow(_)) {
        return vec![];
    }
    let mut specs = crate::tools::specs();
    if matches!(origin, SessionOrigin::User) {
        specs.extend(NAMES.map(spec));
    }
    specs
}

fn spec(name: &str) -> ToolSpec {
    let string = json!({"type":"string","minLength":1});
    let target = json!({"session_id":string});
    let (title, description, properties, required) = match name {
        "spawn_agent" => (
            "Spawn Agent",
            "Start a child in this project. agent is claude, gemini or chatgpt. Returns immediately. Its final answer arrives by itself as a new message once your turn ends, so end the turn instead of polling. Only edit supports a new Git worktree.",
            json!({
                "agent":string,"title":string,"prompt":string,
                "mode":{"type":"string","enum":["read_only","edit"]},
                "use_worktree":{"type":"boolean","default":false},"model":string,"effort":string
            }),
            vec!["agent", "title", "prompt", "mode"],
        ),
        "send_agent_message" => (
            "Send Agent Message",
            "Queue a follow-up for your child. Returns immediately. Replies arrive automatically.",
            json!({"session_id":string,"message":string}),
            vec!["session_id", "message"],
        ),
        "list_subagents" => (
            "List Subagents",
            "List your open children, their session IDs and status.",
            json!({}),
            vec![],
        ),
        "get_agent_status" => (
            "Get Agent Status",
            "Inspect your child's activity, pending decision, queue and worktree.",
            target,
            vec!["session_id"],
        ),
        "read_agent_messages" => (
            "Read Agent Messages",
            "Read your child's messages in chronological order, starting at zero-based offset. Returns status and messages. A partial message is still streaming. Only the unread end of a final answer arrives automatically.",
            json!({
                "session_id":string,"limit":{"type":"integer","minimum":1,"maximum":100},"offset":{"type":"integer","minimum":0}
            }),
            vec!["session_id"],
        ),
        _ => (
            "Interrupt Agent",
            "Interrupt your child's active turn. No message about it follows.",
            target,
            vec!["session_id"],
        ),
    };
    let read_only = matches!(
        name,
        "list_subagents" | "get_agent_status" | "read_agent_messages"
    );
    ToolSpec {
        name: name.into(),
        title: title.into(),
        description: description.into(),
        input_schema: json!({"type":"object","properties":properties,"required":required,"additionalProperties":false}),
        read_only,
        self_confirm: !read_only,
    }
}

/// A plan cannot delegate a write. Never inherit a more permissive provider default.
pub fn delegation(
    parent: ModeRole,
    mode: &str,
    worktree: bool,
) -> Result<(ModeRole, bool), String> {
    match mode {
        "read_only" if !worktree => Ok((ModeRole::Plan, false)),
        "read_only" => Err("A worktree requires edit mode.".into()),
        "edit" if parent == ModeRole::Plan => {
            Err("Plan mode can only delegate read_only tasks.".into())
        }
        "edit" => Ok((parent, parent != ModeRole::BypassPermissions)),
        _ => Err("Expected read_only or edit mode.".into()),
    }
}

pub fn owns_child(caller: &str, parent: Option<&str>) -> bool {
    !caller.trim().is_empty() && parent == Some(caller)
}

pub fn agent_status(model: &Session, queue_len: usize, worktree: Option<&Path>) -> Value {
    let pending = model.pending.first();
    let kind = pending.map(|p| match p.kind {
        PendingKind::Questions(_) => "question",
        PendingKind::Plan { .. } => "plan",
        PendingKind::Edit(_) => "edit",
        PendingKind::Tool => "permission",
    });
    let detail = pending.map(|p| match &p.kind {
        PendingKind::Questions(q) => q
            .iter()
            .map(|q| q.question.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        PendingKind::Plan { plan, .. } => plan.clone(),
        _ => p
            .description
            .clone()
            .unwrap_or_else(|| p.display_name.clone()),
    });
    let end = model.entries.iter().rev().find_map(|e| match &e.kind {
        EntryKind::TurnEnd(t) => Some(t),
        _ => None,
    });
    let error = model.entries.iter().rev().find_map(|e| match &e.kind {
        EntryKind::TurnEnd(t) if t.is_error && !t.errors.is_empty() => Some(t.errors.join("\n")),
        EntryKind::Notice(Notice::Exited { code, stderr }) if *code != Some(0) => {
            Some(if stderr.is_empty() {
                format!("Process exited ({code:?})")
            } else {
                stderr.join("\n")
            })
        }
        EntryKind::Notice(Notice::Error { text, .. }) => Some(text.clone()),
        _ => None,
    });
    let status = match (kind, &model.status) {
        (Some("question"), _) => "waiting_question",
        (Some(_), _) | (_, Status::WaitingForUser) => "waiting_permission",
        (_, Status::Exited { code: Some(0) }) => "finished",
        (_, Status::Exited { .. }) => "failed",
        (_, Status::Draft) => "idle",
        (_, Status::Idle) if crate::model::mailbox::turn_was_interrupted(model) => "interrupted",
        (_, Status::Idle) if end.is_some_and(|t| t.is_error) => "failed",
        (_, Status::Idle) if end.is_some() => "finished",
        (_, Status::Idle) => "idle",
        _ => "working",
    };
    let elapsed = match model.status {
        Status::Working { since, .. } => since.elapsed().as_secs(),
        Status::WaitingForUser => model
            .entries
            .iter()
            .rev()
            .find_map(|e| match &e.kind {
                EntryKind::User(user) if !user.queued && !user.cancelled => user.at,
                _ => None,
            })
            .and_then(|at| at.elapsed().ok())
            .map_or(0, |age| age.as_secs()),
        _ => end.map_or(0, |t| t.duration.as_secs()),
    };
    json!({"status":status,"queue_len":queue_len,"elapsed_secs":elapsed,"pending_kind":kind,
        "pending_detail":detail,"last_error":error,"worktree_path":worktree})
}

pub fn messages(model: &Session, offset: usize, limit: usize) -> Vec<Value> {
    crate::model::mailbox::messages(&model.entries)
        .enumerate().skip(offset).take(limit)
        .map(|(index,(role,text,streaming))| json!({"index":index,"role":role,"text":text,"partial":streaming}))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{FlowSessionPolicy, SubagentPolicy};
    #[test]
    fn only_interactive_parents_advertise_management() {
        let user = specs_for(&SessionOrigin::User);
        let child = specs_for(&SessionOrigin::Subagent(SubagentPolicy {
            parent_session_id: "parent".into(),
            parent_entity_id: None,
            worktree_path: None,
            mode_role: ModeRole::Plan,
        }));
        let flow = specs_for(&SessionOrigin::Flow(FlowSessionPolicy {
            read_only: true,
            tainted: false,
            allow_workspace_tools: false,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: None,
            allow_git_push: false,
            protected_branches: vec![],
            grants: Default::default(),
            private: false,
        }));
        assert!(flow.is_empty());
        assert_eq!(user.len(), child.len() + 6);
        assert!(child.iter().any(|s| s.name == "get_diagnostics"));
        for name in NAMES {
            assert!(!child.iter().any(|s| s.name == name));
            let tool = user.iter().find(|s| s.name == name).unwrap();
            let schema = &tool.input_schema;
            for key in schema["required"].as_array().unwrap() {
                assert!(schema["properties"].get(key.as_str().unwrap()).is_some());
            }
            assert_ne!(tool.read_only, tool.self_confirm);
        }
        assert_eq!(
            spec("spawn_agent").input_schema["properties"]["mode"]["enum"],
            json!(["read_only", "edit"])
        );
    }
    #[test]
    fn rejects_foreign_and_unowned_targets() {
        assert!(!owns_child("a", Some("b")));
        assert!(!owns_child("a", None));
        assert!(!owns_child("", Some("")));
        assert!(owns_child("a", Some("a")));
    }
    #[test]
    fn plan_never_escalates_and_edit_requires_consent_except_bypass() {
        use ModeRole::*;
        assert_eq!(
            delegation(BypassPermissions, "read_only", false),
            Ok((Plan, false))
        );
        assert!(delegation(Plan, "edit", false).is_err());
        assert!(delegation(Default, "read_only", true).is_err());
        assert_eq!(delegation(Default, "edit", true), Ok((Default, true)));
        assert_eq!(
            delegation(BypassPermissions, "edit", true),
            Ok((BypassPermissions, false))
        );
    }
    #[test]
    fn status_includes_queue_and_exit() {
        let mut s = Session::draft(Default::default(), Default::default());
        assert_eq!(
            agent_status(&s, 2, None),
            json!({"status":"idle","queue_len":2,"elapsed_secs":0,
            "pending_kind":null,"pending_detail":null,"last_error":null,"worktree_path":null})
        );
        s.status = Status::Exited { code: Some(1) };
        let status = agent_status(&s, 0, Some(Path::new("wt")));
        assert_eq!(status["status"], "failed");
        assert_eq!(status["worktree_path"], "wt");
    }
}
