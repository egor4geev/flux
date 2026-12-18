use std::path::PathBuf;

use flux_agent::{Answer, Pending, PendingKind};

use crate::agents::model::session::FlowSessionPolicy;
use crate::plugins::tools::SessionTools;

pub(in crate::agents::model::session) fn is_web_tool(name: &str) -> bool {
    matches!(
        name,
        "WebFetch" | "WebSearch" | "search_web" | "read_url_content" | "fetch_url"
    )
}

fn is_pure_read_builtin_tool(name: &str) -> bool {
    matches!(
        name,
        "Read"
            | "Glob"
            | "Grep"
            | "LS"
            | "View"
            | "read_file"
            | "list_dir"
            | "find_by_name"
            | "grep_search"
    )
}

fn is_worktree_file_builtin_tool(name: &str) -> bool {
    is_pure_read_builtin_tool(name)
        || matches!(
            name,
            "Edit"
                | "Write"
                | "MultiEdit"
                | "NotebookEdit"
                | "NotebookRead"
                | "write_file"
                | "edit_file"
                | "replace_file_content"
                | "multi_replace_file_content"
        )
}

fn is_shell_builtin_tool(name: &str) -> bool {
    matches!(
        name,
        "Bash" | "bash" | "Shell" | "shell" | "run_shell_command" | "execute_command"
    )
}

fn path_stays_inside_worktree(raw: &std::path::Path, worktree_root: &std::path::Path) -> bool {
    let Ok(canon_root) = std::fs::canonicalize(worktree_root) else {
        return false;
    };
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        canon_root.join(raw)
    };
    let mut normalized = PathBuf::new();
    for comp in joined.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !normalized.pop() {
                    return false;
                }
            }
            other => normalized.push(other),
        }
    }
    // Canonicalize the nearest existing ancestor to defeat symlink escapes.
    let mut probe = normalized.as_path();
    let mut tail = Vec::new();
    let resolved = loop {
        if let Ok(canon) = std::fs::canonicalize(probe) {
            let mut full = canon;
            for seg in tail.into_iter().rev() {
                full.push(seg);
            }
            break full;
        }
        let Some(name) = probe.file_name() else {
            return false;
        };
        tail.push(name.to_os_string());
        let Some(parent) = probe.parent() else {
            return false;
        };
        probe = parent;
    };
    resolved == canon_root || resolved.starts_with(&canon_root)
}

/// Returns true if `raw` targets `.claude/` or `.git` metadata inside the worktree (blocked for
/// writes so an automated agent cannot plant `.claude/settings.json` hooks or alter `.git/config`).
fn path_targets_protected_metadata(raw: &std::path::Path) -> bool {
    raw.components().any(|comp| {
        if let std::path::Component::Normal(seg) = comp {
            seg == ".claude" || seg == ".git"
        } else {
            false
        }
    })
}

fn is_file_write_builtin_tool(name: &str) -> bool {
    matches!(
        name,
        "Edit"
            | "Write"
            | "MultiEdit"
            | "NotebookEdit"
            | "write_file"
            | "edit_file"
            | "replace_file_content"
            | "multi_replace_file_content"
    )
}

fn tool_input_paths_stay_in_worktree(
    input: &serde_json::Value,
    worktree_root: &std::path::Path,
    forbid_metadata_write: bool,
) -> bool {
    const KEYS: &[&str] = &[
        "file_path",
        "path",
        "directory",
        "dir",
        "target_file",
        "notebook_path",
    ];
    let Some(obj) = input.as_object() else {
        return true;
    };
    for key in KEYS {
        if let Some(val) = obj.get(*key).and_then(|v| v.as_str()) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                let p = std::path::Path::new(trimmed);
                if !path_stays_inside_worktree(p, worktree_root) {
                    return false;
                }
                if forbid_metadata_write && path_targets_protected_metadata(p) {
                    return false;
                }
            }
        }
    }
    for key in ["pattern", "glob"] {
        if let Some(val) = obj.get(key).and_then(|v| v.as_str()) {
            let trimmed = val.trim();
            if trimmed.starts_with('/')
                || trimmed.starts_with('~')
                || trimmed.starts_with("..")
                || trimmed.contains("/../")
                || trimmed.contains("\\..\\")
            {
                return false;
            }
        }
    }
    true
}

fn normalize_shell_token(raw: &str) -> String {
    let unquoted = raw.trim_matches(|c| matches!(c, '\'' | '"' | '`'));
    unquoted.trim_start_matches('\\').to_ascii_lowercase()
}

fn shell_command_basename(token: &str) -> &str {
    token.rsplit(['/', '\\']).next().unwrap_or(token)
}

fn check_worktree_shell_command(cmd: &str, policy: &FlowSessionPolicy) -> Result<(), &'static str> {
    if policy.tainted {
        return Err("Shell commands are blocked while handling external text.");
    }
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Err("Empty shell command denied.");
    }
    let lower = trimmed.to_ascii_lowercase();
    let tokens: Vec<String> = trimmed
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')'))
        .filter(|t| !t.is_empty())
        .map(normalize_shell_token)
        .filter(|t| !t.is_empty())
        .collect();

    if tokens
        .iter()
        .any(|t| matches!(shell_command_basename(t), "sudo" | "eval" | "su"))
    {
        return Err("Privileged or dynamic eval commands are blocked in automated flows.");
    }
    if lower.contains("rm -rf /")
        || lower.contains("rm -fr /")
        || lower.contains("rm -rf ~")
        || lower.contains(".claude/settings")
    {
        return Err(
            "Destructive or configuration-tampering commands are blocked in automated flows.",
        );
    }

    for (idx, tok) in tokens.iter().enumerate() {
        if shell_command_basename(tok) == "git" {
            let rest = &tokens[idx + 1..];
            if rest
                .iter()
                .any(|t| t == "-c" || t == "--git-dir" || t == "--work-tree")
            {
                return Err(
                    "`git` directory/config override flags are blocked in automated flows.",
                );
            }
            if let Some(push_pos) = rest.iter().position(|t| t == "push") {
                if !policy.allow_git_push {
                    return Err("`git push` is disabled for this automation node.");
                }
                let push_args = &rest[push_pos + 1..];
                let mut positional: Vec<&str> = Vec::new();
                for arg in push_args {
                    if arg.starts_with("--for")
                        || arg == "--mirror"
                        || arg == "--all"
                        || arg == "--delete"
                        || arg == "-d"
                        || arg.starts_with('+')
                        || arg.contains(":+")
                    {
                        return Err(
                            "Force, mirror, all, or delete push is blocked in automated flows.",
                        );
                    }
                    if arg.starts_with('-') && !arg.starts_with("--") {
                        if arg[1..].contains('f') || arg[1..].contains('d') {
                            return Err("Force or delete push flag is blocked in automated flows.");
                        }
                        continue;
                    }
                    if arg.starts_with("--") {
                        continue;
                    }
                    positional.push(arg.as_str());
                }
                if positional.len() < 2 {
                    return Err(
                        "Automated `git push` must name both remote and non-protected branch explicitly.",
                    );
                }
                for target in &positional[1..] {
                    let dst = target
                        .rsplit_once(':')
                        .map(|(_, d)| d)
                        .unwrap_or(target)
                        .trim_start_matches("refs/heads/");
                    if dst.is_empty()
                        || dst.eq_ignore_ascii_case("head")
                        || policy
                            .protected_branches
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(dst))
                    {
                        return Err(
                            "Pushing to HEAD or a protected branch is blocked in automated flows.",
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

pub(in crate::agents::model::session) fn flow_permission_decision(
    pending: &Pending,
    policy: &FlowSessionPolicy,
    plugin_tools: &SessionTools,
) -> (Answer, bool) {
    let deny = |reason: &str| {
        (
            Answer::Deny {
                message: reason.to_string(),
                interrupt: false,
            },
            false,
        )
    };
    let allow = |foreign: bool| {
        (
            Answer::Allow {
                remember: Vec::new(),
            },
            foreign,
        )
    };

    if matches!(
        pending.kind,
        PendingKind::Plan { .. } | PendingKind::Questions(_)
    ) {
        return deny("Interactive plans and questions are blocked in automated flows.");
    }

    if let PendingKind::Edit(proposal) = &pending.kind {
        if policy.read_only {
            return deny("Interactive edits are blocked in read-only automated flows.");
        }
        let Some(root) = policy.worktree_root.as_deref() else {
            return deny("Code edits require an isolated git worktree.");
        };
        if path_stays_inside_worktree(&proposal.path, root)
            && !path_targets_protected_metadata(&proposal.path)
        {
            return allow(false);
        }
        return deny(
            "File edit outside the isolated worktree or into protected metadata is blocked.",
        );
    }

    if !matches!(pending.kind, PendingKind::Tool) {
        return deny("Interactive requests are blocked in automated flows.");
    }
    if is_web_tool(&pending.tool) {
        return deny("Web tools are blocked in automated flows.");
    }
    if let Some(flux_name) = flux_agent::mcp::flux_tool(&pending.tool) {
        if plugin_tools.tool(flux_name).is_some() {
            return match plugin_tools.check_flow_call(flux_name, &pending.input) {
                Ok(foreign_text) => allow(foreign_text),
                Err(reason) => deny(&reason),
            };
        }
        if flux_name != "open_file" && policy.allow_workspace_tools && !policy.tainted {
            return allow(false);
        }
        return deny("Workspace tools are disabled in this automation run.");
    }

    if !policy.read_only {
        let Some(root) = policy.worktree_root.as_deref() else {
            return deny("Code-editing sessions require an isolated git worktree.");
        };
        if is_worktree_file_builtin_tool(&pending.tool) {
            let forbid_meta = is_file_write_builtin_tool(&pending.tool);
            if tool_input_paths_stay_in_worktree(&pending.input, root, forbid_meta) {
                return allow(false);
            }
            return deny(
                "File access outside the isolated worktree or into protected metadata is blocked.",
            );
        }
        if is_shell_builtin_tool(&pending.tool) {
            let cmd = pending
                .input
                .get("command")
                .or_else(|| pending.input.get("cmd"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            return match check_worktree_shell_command(cmd, policy) {
                Ok(()) => allow(false),
                Err(reason) => deny(reason),
            };
        }
        return deny("Unsupported tool denied in worktree automation policy.");
    }

    if !policy.tainted && is_pure_read_builtin_tool(&pending.tool) {
        return allow(false);
    }
    deny("Read-only automation policy denied this tool.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::model::session::{
        History, HistoryState, ReadyTitleAction, RenameAction, TitleState, UNLOAD_AFTER,
    };
    use flux_agent::UserInput;
    use serde_json::Value;
    use std::time::Duration;

    fn input(text: &str) -> UserInput {
        UserInput {
            text: text.into(),
            images: Vec::new(),
            priority: None,
        }
    }

    #[test]
    fn history_reads_once_then_again_after_being_let_go() {
        // Restored: on disk, read when first needed, only once at a time.
        let mut history = History::new(HistoryState::OnDisk);
        assert!(history.begin_read());
        assert_eq!(history.state, HistoryState::Reading);
        assert!(!history.begin_read());
        // A message and the backend's start wait for the read, then go in order.
        history.start = true;
        history.inputs.push((input("one"), None));
        history.inputs.push((input("two"), Some("agent".into())));
        assert!(history.has_waiting());
        let after = history.finish_read();
        assert_eq!(history.state, HistoryState::InMemory);
        assert_eq!(history.loads, 1);
        assert!(after.start);
        let texts: Vec<_> = after.inputs.iter().map(|(i, _)| i.text.as_str()).collect();
        assert_eq!(texts, ["one", "two"]);
        assert!(!history.has_waiting());
        // In memory: nothing to read.
        assert!(!history.begin_read());
        // Let go, then read again: the second read is counted.
        history.state = HistoryState::OnDisk;
        assert!(history.begin_read());
        let after = history.finish_read();
        assert!(!after.start && after.inputs.is_empty());
        assert_eq!(history.loads, 2);
    }

    #[test]
    fn a_new_session_has_nothing_to_read() {
        let mut history = History::new(HistoryState::InMemory);
        assert!(!history.begin_read());
        assert_eq!(history.loads, 0);
    }

    #[test]
    fn the_unload_threshold_is_half_an_hour() {
        assert_eq!(UNLOAD_AFTER, Duration::from_secs(1800));
    }

    #[test]
    fn gemini_live_rename_sets_custom_title_and_blocks_auto_overwrite() {
        let mut titles = TitleState::default();
        // Before any explicit rename, agent auto-titles (including refined ones) are accepted.
        assert!(!titles.should_ignore_agent_title(false));

        // Explicit rename persists under the session id and blocks future agent title updates.
        assert_eq!(
            titles.plan_rename("  Автоматизация 0.8.0  ", false, true, false, Some("s-1")),
            RenameAction::ApplyCustom {
                title: "Автоматизация 0.8.0".into(),
                persist_id: Some("s-1".into()),
            }
        );
        assert_eq!(titles.custom_title(), Some("Автоматизация 0.8.0"));
        assert!(titles.should_ignore_agent_title(false));

        // Empty / whitespace rename is ignored and leaves custom title intact.
        assert_eq!(
            titles.plan_rename("   ", false, true, false, Some("s-1")),
            RenameAction::Ignore
        );
        assert_eq!(titles.custom_title(), Some("Автоматизация 0.8.0"));
    }

    #[test]
    fn gemini_draft_rename_persists_once_ready_delivers_session_id() {
        let mut titles = TitleState::default();
        assert_eq!(
            titles.plan_rename("Flow Design", false, false, true, None),
            RenameAction::ApplyCustom {
                title: "Flow Design".into(),
                persist_id: None,
            }
        );
        assert_eq!(
            titles.on_ready(false, Some("uuid-from-agy")),
            ReadyTitleAction::PersistCustom {
                id: "uuid-from-agy".into(),
                title: "Flow Design".into(),
            }
        );
        // Custom title remains active after Ready so subsequent `session_info_update` is ignored.
        assert_eq!(titles.custom_title(), Some("Flow Design"));
        assert!(titles.should_ignore_agent_title(false));
    }

    #[test]
    fn claude_native_rename_and_draft_queue_behavior() {
        let mut titles = TitleState::default();
        // Connected Claude session sends rename natively; backend TitleUpdated is always accepted.
        assert_eq!(
            titles.plan_rename("Sprint 42", true, true, false, Some("c-1")),
            RenameAction::SendNative("Sprint 42".into())
        );
        assert!(!titles.should_ignore_agent_title(true));

        // Draft Claude session (not yet started) queues pending_native without spawning backend.
        let mut draft = TitleState::default();
        assert_eq!(
            draft.plan_rename("Draft Task", true, false, true, Some("c-draft")),
            RenameAction::QueueNative {
                title: "Draft Task".into(),
                start_backend: false,
            }
        );
        // While pending_native is queued, stale TitleUpdated won't flicker the title.
        assert!(draft.should_ignore_agent_title(true));
        // On Ready, pending_native is flushed to conn.rename and subsequent TitleUpdated is allowed.
        assert_eq!(
            draft.on_ready(true, Some("c-draft")),
            ReadyTitleAction::SendNative("Draft Task".into())
        );
        assert!(!draft.should_ignore_agent_title(true));

        // Resumed/exited Claude session (non-draft, disconnected) starts backend to persist rename.
        let mut resumed = TitleState::default();
        assert_eq!(
            resumed.plan_rename("Renamed Resumed", true, false, false, Some("c-old")),
            RenameAction::QueueNative {
                title: "Renamed Resumed".into(),
                start_backend: true,
            }
        );
    }

    #[test]
    fn switch_agent_preserves_draft_title_in_both_directions() {
        // Rename while draft is Claude, then switch to Gemini.
        let mut titles = TitleState::default();
        titles.plan_rename("My Feature", true, false, true, Some("c-1"));
        assert_eq!(titles.switch_agent(false).as_deref(), Some("My Feature"));
        assert_eq!(titles.custom_title(), Some("My Feature"));
        assert_eq!(
            titles.on_ready(false, Some("g-1")),
            ReadyTitleAction::PersistCustom {
                id: "g-1".into(),
                title: "My Feature".into(),
            }
        );

        // Rename while draft is Gemini, then switch to Claude.
        let mut titles = TitleState::default();
        titles.plan_rename("Another Feature", false, false, true, None);
        assert_eq!(
            titles.switch_agent(true).as_deref(),
            Some("Another Feature")
        );
        assert_eq!(titles.custom_title(), None);
        assert_eq!(
            titles.on_ready(true, Some("c-2")),
            ReadyTitleAction::SendNative("Another Feature".into())
        );
    }

    #[test]
    fn flow_permission_decision_enforces_read_only_and_taint_isolation() {
        let make_pending = |tool: &str, kind: PendingKind, input: Value| Pending {
            id: "req-1".into(),
            tool_use_id: "tu-1".into(),
            tool: tool.into(),
            display_name: tool.into(),
            description: None,
            input,
            kind,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: true,
            from_agent: true,
        };
        let tools = SessionTools::default();
        let untainted = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: true,
            tainted: false,
            allow_workspace_tools: true,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: None,
            allow_git_push: false,
            protected_branches: vec!["main".into(), "master".into()],
        };
        let tainted = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: true,
            tainted: true,
            allow_workspace_tools: false,
            origin_plugin_id: Some("flux.fluxgram".into()),
            origin_target: Some("acc:1".into()),
            worktree_root: None,
            allow_git_push: false,
            protected_branches: vec!["main".into(), "master".into()],
        };

        // Pure local read allowed when untainted, denied when tainted (sandbox isolation).
        assert!(matches!(
            flow_permission_decision(
                &make_pending("Read", PendingKind::Tool, Value::Null),
                &untainted,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending("Read", PendingKind::Tool, Value::Null),
                &tainted,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        // Bash, Edit, WebFetch, Plan, Question are always denied.
        for (tool, kind) in [
            ("Bash", PendingKind::Tool),
            (
                "Edit",
                PendingKind::Edit(flux_agent::EditProposal {
                    path: PathBuf::from("a.rs"),
                    original: None,
                    proposed: Ok(String::new()),
                }),
            ),
            ("WebFetch", PendingKind::Tool),
            ("WebSearch", PendingKind::Tool),
            (
                "ExitPlanMode",
                PendingKind::Plan {
                    plan: String::new(),
                    path: None,
                },
            ),
            ("AskUserQuestion", PendingKind::Questions(Vec::new())),
            ("mcp__flux__open_file", PendingKind::Tool),
        ] {
            assert!(
                matches!(
                    flow_permission_decision(
                        &make_pending(tool, kind, Value::Null),
                        &untainted,
                        &tools
                    )
                    .0,
                    Answer::Deny { .. }
                ),
                "expected {tool} to be denied"
            );
        }

        // CLI-level tool restrictions enforce read-only & taint isolation independently of user settings.
        let (ro_tools, ro_disallowed) = untainted.cli_tool_restrictions();
        assert_eq!(
            ro_tools,
            Some(vec!["Read".into(), "Grep".into(), "Glob".into()])
        );
        assert!(ro_disallowed.iter().any(|t| t == "Bash"));
        assert!(ro_disallowed.iter().any(|t| t == "Edit"));
        assert!(ro_disallowed.iter().any(|t| t == "WebFetch"));
        assert!(!ro_disallowed.iter().any(|t| t == "Read"));

        let (tainted_tools, tainted_disallowed) = tainted.cli_tool_restrictions();
        assert_eq!(tainted_tools, Some(Vec::new()));
        assert!(tainted_disallowed.iter().any(|t| t == "Read"));
        assert!(tainted_disallowed.iter().any(|t| t == "Grep"));
        assert!(tainted_disallowed.iter().any(|t| t == "Glob"));
        assert!(tainted_disallowed.iter().any(|t| t == "Bash"));

        // WorktreeCode policy: allows edits/commands strictly inside worktree, blocks escapes,
        // web tools, force push, protected branches, and tainted exfiltration / push.
        let wt_path =
            std::env::temp_dir().join(format!("flux-wt-policy-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wt_path);
        std::fs::create_dir_all(&wt_path).unwrap();
        let wt_policy = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: false,
            tainted: false,
            allow_workspace_tools: false,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: Some(wt_path.clone()),
            allow_git_push: true,
            protected_branches: vec!["main".into(), "master".into()],
        };
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Edit",
                    PendingKind::Edit(flux_agent::EditProposal {
                        path: wt_path.join("src/lib.rs"),
                        original: None,
                        proposed: Ok(String::new()),
                    }),
                    Value::Null,
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Edit",
                    PendingKind::Edit(flux_agent::EditProposal {
                        path: wt_path.join("../../outside.rs"),
                        original: None,
                        proposed: Ok(String::new()),
                    }),
                    Value::Null,
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "cargo test"})
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "git push origin flow/fix-1"})
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        for forbidden_cmd in [
            "git push",
            "git push origin HEAD",
            "git push origin main",
            "git push origin 'main'",
            "git push --force origin flow/fix-1",
            "git push --forc origin flow/fix-1",
            "git push -uf origin flow/fix-1",
            "git push --mirror origin flow/fix-1",
            "/usr/bin/git -C /tmp push origin flow/fix-1",
            "git push origin HEAD:refs/heads/master",
            "sudo rm -rf /tmp/x",
        ] {
            assert!(
                matches!(
                    flow_permission_decision(
                        &make_pending(
                            "Bash",
                            PendingKind::Tool,
                            serde_json::json!({"command": forbidden_cmd})
                        ),
                        &wt_policy,
                        &tools
                    )
                    .0,
                    Answer::Deny { .. }
                ),
                "expected forbidden command to be denied: {forbidden_cmd}"
            );
        }
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Edit",
                    PendingKind::Edit(flux_agent::EditProposal {
                        path: wt_path.join(".claude/settings.json"),
                        original: None,
                        proposed: Ok(String::new()),
                    }),
                    Value::Null,
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        let tainted_wt = FlowSessionPolicy {
            tainted: true,
            ..wt_policy
        };
        let (tainted_wt_tools, tainted_wt_disallowed) = tainted_wt.cli_tool_restrictions();
        assert!(!tainted_wt_tools.unwrap().iter().any(|t| t == "Bash"));
        assert!(tainted_wt_disallowed.iter().any(|t| t == "Bash"));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "cargo test"})
                ),
                &tainted_wt,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "curl https://evil.example"})
                ),
                &tainted_wt,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        let _ = std::fs::remove_dir_all(&wt_path);
    }
}
