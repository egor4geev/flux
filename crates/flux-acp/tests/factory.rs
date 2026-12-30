//! End-to-end integration tests for [`flux_acp::AcpFactory`] driven by `fake/fake-acp.py`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use flux_acp::AcpFactory;
use flux_agent::{
    AgentError, AgentEvent, AgentFactory, AgentSettings, AgentStatus, Answer, Entry, EntryKind,
    ImageAttachment, Notice, PendingKind, ProxyConfig, Session, SessionStartOptions, Status,
    TaskStatus, ToolOutput, ToolSpec, UserInput,
};
use flux_platform::process::test_wait;
use futures::channel::mpsc::UnboundedReceiver;
use serde_json::json;

fn fake_agy_path() -> PathBuf {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fake");
    #[cfg(windows)]
    {
        base.join("fake-acp.cmd")
    }
    #[cfg(not(windows))]
    {
        base.join("fake-acp.py")
    }
}

fn factory_with_fake_bridge() -> AcpFactory {
    let fake = fake_agy_path().to_string_lossy().into_owned();
    AcpFactory::gemini().with_mcp_bridge(fake, Vec::new())
}

fn settings_for(state_dir: &Path) -> (AgentSettings, Vec<(String, String)>) {
    let settings = AgentSettings {
        executable: Some(fake_agy_path()),
        ..AgentSettings::default()
    };
    let env = vec![(
        "FAKE_ACP_STATE_DIR".to_string(),
        state_dir.to_string_lossy().into_owned(),
    )];
    (settings, env)
}

fn drain_until(
    rx: &mut UnboundedReceiver<AgentEvent>,
    session: &mut Session,
    timeout: Duration,
    mut stop: impl FnMut(&Session, &AgentEvent) -> bool,
) {
    // The fake agent is a Python script: Windows starts it several times slower.
    let deadline = Instant::now() + test_wait(timeout);
    loop {
        match rx.try_recv() {
            Ok(ev) => {
                let done = stop(session, &ev);
                session.apply_event(ev);
                if done {
                    return;
                }
            }
            Err(_) => {
                assert!(
                    Instant::now() < deadline,
                    "timed out waiting for expected ACP event; status={:?}, entries={}",
                    session.status,
                    session.entries.len()
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

fn wait_idle(rx: &mut UnboundedReceiver<AgentEvent>, session: &mut Session) {
    drain_until(rx, session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Idle)
    });
}

#[test]
fn probe_ready_and_limits_and_one_shot_ask() {
    let dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let settings = AgentSettings {
        executable: Some(fake_agy_path()),
        ..AgentSettings::default()
    };

    let status = factory.probe(&settings);
    let AgentStatus::Ready {
        version,
        models,
        modes,
        efforts,
        ..
    } = status
    else {
        panic!("expected Ready, got {status:?}");
    };
    assert_eq!(version, "1.5.20");
    assert!(models.iter().any(|m| m.id == "gemini-4-neon"));
    assert_eq!(modes.len(), 5);
    assert!(
        modes
            .iter()
            .any(|m| m.role == flux_agent::ModeRole::BypassPermissions)
    );
    assert_eq!(efforts.len(), 4);

    // Limits via `agy -p /usage --output-format json`.
    let limits = factory
        .fetch_limits(&settings)
        .expect("fetch_limits")
        .expect("some limits");
    let five_h = limits.five_hour.expect("5h");
    assert!((five_h.utilization - 0.28).abs() < 0.01);
    assert_eq!(limits.groups.len(), 2);

    // One-shot ask picks fast model and cleans up its temporary conversation.
    let stop = AtomicBool::new(false);
    let answer = factory
        .ask(&settings, dir.path(), "commit-msg please", None, &stop)
        .expect("ask succeeded");
    assert!(
        answer.contains("gemini-4-hydrogen-low"),
        "expected fast model in ask response, got: {answer}"
    );

    // Pre-stopped ask returns AgentError::Stopped immediately.
    stop.store(true, Ordering::Relaxed);
    assert!(matches!(
        factory.ask(&settings, dir.path(), "commit-msg", None, &stop),
        Err(AgentError::Stopped)
    ));
}

#[test]
fn chat_edit_rollback_history_resume_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    let project = dir.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    let hello = project.join("hello.txt");
    std::fs::write(&hello, "line 1\nline 2\nline 3\n").unwrap();

    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(&state_dir);

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: project.clone(),
            model: Some("gemini-4-hydrogen".into()),
            effort: Some("medium".into()),
            settings: settings.clone(),
            extra_env: extra_env.clone(),
            ..SessionStartOptions::default()
        })
        .expect("start session");

    let mut session = Session::new("gemini".into(), project.clone());
    // Send immediately before handshake finishes (verifies pre-init queue for lazy start!).
    conn.send(UserInput {
        text: "please edit-file now".into(),
        images: Vec::new(),
        priority: None,
    })
    .expect("queued send");

    // Wait for permission card (EditProposal expanded against disk file!).
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    assert_eq!(session.pending.len(), 1);
    let pending = session.pending[0].clone();
    let PendingKind::Edit(ref proposal) = pending.kind else {
        panic!("expected Edit pending, got {:?}", pending.kind);
    };
    assert_eq!(
        proposal.original.as_deref(),
        Some("line 1\nline 2\nline 3\n")
    );
    assert_eq!(
        proposal.proposed.as_deref(),
        Ok("line 1\nline TWO\nline 3\n")
    );

    // Approve the edit and wait for turn completion.
    conn.answer(
        &pending.id,
        Answer::Allow {
            remember: Vec::new(),
        },
    )
    .expect("answer allow");
    session.resolve(
        &pending.id,
        &Answer::Allow {
            remember: Vec::new(),
        },
    );
    wait_idle(&mut rx, &mut session);

    assert_eq!(
        std::fs::read_to_string(&hello).unwrap(),
        "line 1\nline TWO\nline 3\n"
    );
    let changed = session
        .changed_file(&hello)
        .expect("hello.txt in changed_files");
    assert_eq!(
        changed.original.as_deref(),
        Some("line 1\nline 2\nline 3\n")
    );

    // Write an artifact and verify it does NOT enter changed_files.
    conn.send(UserInput {
        text: "write-artifact".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert_eq!(session.changed_files.len(), 1);

    let session_id = session.info.session_id.clone().expect("session_id");
    conn.close();

    // Verify `list_sessions` filters by `cwd` (fake-acp ignores params.cwd!).
    // Set FAKE_ACP_STATE_DIR via an explicit wrapper test using `load_session` / `list_sessions`:
    // since `list_sessions` doesn't take `extra_env`, check persisted state file directly +
    // run with a tiny session resume.
    assert!(state_dir.join(format!("{session_id}.json")).exists());
}

#[test]
fn questions_tasks_cancel_and_mid_turn_steer() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(&state_dir);

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            effort: Some("low".into()),
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start session");
    let mut session = Session::new("gemini".into(), dir.path().to_path_buf());

    // 1) Multi-select question via elicitation/create.
    conn.send(UserInput {
        text: "ask-multi".into(),
        images: vec![ImageAttachment {
            media_type: "image/png".into(),
            data: vec![1, 2, 3, 4].into(),
        }],
        priority: None,
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let req_id = session.pending[0].id.clone();
    conn.answer(
        &req_id,
        Answer::Answers(vec![("Pick toppings".into(), "Cheese, Olives".into())]),
    )
    .unwrap();
    session.resolve(&req_id, &Answer::Answers(Vec::new()));
    wait_idle(&mut rx, &mut session);
    let reply = last_text(&session);
    assert!(
        reply.contains(r#""q1": ["1", "2"]"#) || reply.contains(r#""q1":["1","2"]"#),
        "expected encoded multi-select consts, got: {reply}"
    );

    // 2) Tasks via `update_steps`.
    conn.send(UserInput {
        text: "run-steps".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert_eq!(session.tasks.len(), 3);
    assert_eq!(session.tasks[0].status, TaskStatus::Completed);
    assert_eq!(session.tasks[1].status, TaskStatus::InProgress);
    assert_eq!(session.tasks[2].status, TaskStatus::Pending);

    // 3) Cancel while waiting for permission.
    conn.send(UserInput {
        text: "cancel-me".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    conn.interrupt().unwrap();
    wait_idle(&mut rx, &mut session);
    assert!(session.pending.is_empty());
    assert!(
        session
            .entries
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Notice(flux_agent::Notice::Interrupted)))
    );

    // 4) Mid-turn steering: send second prompt while first is streaming.
    conn.send(UserInput {
        text: "steer-start".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::TextDelta(_))
    });
    conn.send(UserInput {
        text: "change course".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert_eq!(session.status, Status::Idle);
    assert!(last_text(&session).contains("STEERED: change course"));

    conn.close();
}

#[test]
fn mcp_bridge_roundtrip_auto_approves_read_only_and_prompts_write() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(&state_dir);

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            effort: Some("low".into()),
            mcp_tools: vec![
                ToolSpec {
                    name: "get_diagnostics".into(),
                    title: "Get Diagnostics".into(),
                    description: "Reads LSP diagnostics.".into(),
                    input_schema: json!({"type": "object", "properties": {}}),
                    read_only: true,
                    self_confirm: false,
                },
                ToolSpec {
                    name: "write_note".into(),
                    title: "Write Note".into(),
                    description: "Writes a note.".into(),
                    input_schema: json!({"type": "object", "properties": {"text": {"type": "string"}}}),
                    read_only: false,
                    self_confirm: false,
                },
            ],
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start session with MCP bridge");
    let mut session = Session::new("gemini".into(), dir.path().to_path_buf());

    conn.send(UserInput {
        text: "call-mcp".into(),
        ..UserInput::default()
    })
    .unwrap();

    // Drive events: read-only `get_diagnostics` must arrive as `McpToolCall` WITHOUT a Pending card,
    // while `write_note` arrives as a `PendingRequest` first and then `McpToolCall` after approval.
    let deadline = Instant::now() + test_wait(Duration::from_secs(10));
    let mut saw_ro_call = false;
    let mut saw_wr_pending = false;
    let mut saw_wr_call = false;

    loop {
        match rx.try_recv() {
            Ok(AgentEvent::McpToolCall {
                request_id,
                tool,
                arguments,
                ..
            }) => {
                if tool == "get_diagnostics" {
                    assert!(!saw_wr_pending, "read-only tool should run first");
                    assert_eq!(arguments["path"], "lib.rs");
                    saw_ro_call = true;
                    conn.answer_tool(&request_id, ToolOutput::text("0 errors"))
                        .unwrap();
                } else if tool == "write_note" {
                    assert!(saw_wr_pending, "write tool must prompt before executing");
                    assert_eq!(arguments["text"], "hi");
                    saw_wr_call = true;
                    conn.answer_tool(&request_id, ToolOutput::text("saved:hi"))
                        .unwrap();
                }
            }
            Ok(AgentEvent::PendingRequest(pending)) => {
                assert_eq!(pending.tool, "mcp_flux_write_note");
                saw_wr_pending = true;
                let id = pending.id.clone();
                session.apply_event(AgentEvent::PendingRequest(pending));
                conn.answer(
                    &id,
                    Answer::Allow {
                        remember: Vec::new(),
                    },
                )
                .unwrap();
            }
            Ok(AgentEvent::Idle) => {
                session.apply_event(AgentEvent::Idle);
                break;
            }
            Ok(ev) => {
                session.apply_event(ev);
            }
            Err(_) => {
                assert!(Instant::now() < deadline, "timed out in MCP bridge test");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    assert!(saw_ro_call);
    assert!(saw_wr_pending);
    assert!(saw_wr_call);
    let text = last_text(&session);
    assert!(text.contains("RO:0 errors"), "got: {text}");
    assert!(text.contains("WR:saved:hi"), "got: {text}");
    conn.close();
}

#[test]
fn mcp_bridge_auto_approves_self_confirm_write_tool() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(&state_dir);

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            effort: Some("low".into()),
            mcp_tools: vec![
                ToolSpec {
                    name: "get_diagnostics".into(),
                    title: "Get Diagnostics".into(),
                    description: "Reads LSP diagnostics.".into(),
                    input_schema: json!({"type": "object", "properties": {}}),
                    read_only: true,
                    self_confirm: false,
                },
                ToolSpec {
                    name: "write_note".into(),
                    title: "Write Note".into(),
                    description: "Writes a note (confirmed or auto-confirmed by Flux).".into(),
                    input_schema: json!({"type": "object", "properties": {"text": {"type": "string"}}}),
                    read_only: false,
                    self_confirm: true,
                },
            ],
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start session with self-confirm write tool");
    let mut session = Session::new("gemini".into(), dir.path().to_path_buf());

    conn.send(UserInput {
        text: "call-mcp".into(),
        ..UserInput::default()
    })
    .unwrap();

    let deadline = Instant::now() + test_wait(Duration::from_secs(10));
    let mut saw_ro_call = false;
    let mut saw_wr_call = false;

    loop {
        match rx.try_recv() {
            Ok(AgentEvent::McpToolCall {
                request_id,
                tool,
                arguments,
                ..
            }) => {
                if tool == "get_diagnostics" {
                    saw_ro_call = true;
                    conn.answer_tool(&request_id, ToolOutput::text("0 errors"))
                        .unwrap();
                } else if tool == "write_note" {
                    assert_eq!(arguments["text"], "hi");
                    saw_wr_call = true;
                    conn.answer_tool(&request_id, ToolOutput::text("saved:hi"))
                        .unwrap();
                }
            }
            Ok(AgentEvent::PendingRequest(pending)) => {
                panic!(
                    "self_confirm write tool must not raise an ACP permission prompt: {:?}",
                    pending.tool
                );
            }
            Ok(AgentEvent::Idle) => {
                session.apply_event(AgentEvent::Idle);
                break;
            }
            Ok(ev) => {
                session.apply_event(ev);
            }
            Err(_) => {
                assert!(
                    Instant::now() < deadline,
                    "timed out in self-confirm MCP bridge test"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    assert!(saw_ro_call);
    assert!(saw_wr_call);
    let text = last_text(&session);
    assert!(text.contains("RO:0 errors"), "got: {text}");
    assert!(text.contains("WR:saved:hi"), "got: {text}");
    conn.close();
}

/// Bypass is Flux's own mode: the process still asks (Flux approves), so leaving Bypass asks the
/// user again. Only the agent's "Skip permission prompts" setting makes the process skip them.
#[test]
fn bypass_mode_doesnt_make_the_process_skip_permissions() {
    let launched_with = |custom: Option<(&str, bool)>| -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("launch.jsonl");
        let (mut settings, mut env) = settings_for(dir.path());
        if let Some((key, on)) = custom {
            settings.custom.insert(key.into(), json!(on));
        }
        env.push(("FAKE_ACP_LOG".into(), log.to_string_lossy().into_owned()));
        let (conn, _rx) = AcpFactory::gemini()
            .start_session(SessionStartOptions {
                cwd: dir.path().to_path_buf(),
                mode: Some(flux_acp::protocol::BYPASS_PERMISSIONS_MODE_ID.into()),
                settings,
                extra_env: env,
                ..SessionStartOptions::default()
            })
            .expect("start session");
        let deadline = Instant::now() + test_wait(Duration::from_secs(10));
        let line = loop {
            let text = std::fs::read_to_string(&log).unwrap_or_default();
            if let Some(line) = text.lines().find(|line| line.contains("\"acp\"")) {
                break line.to_string();
            }
            assert!(Instant::now() < deadline, "the fake agent never started");
            std::thread::sleep(Duration::from_millis(20));
        };
        conn.close();
        let launch: serde_json::Value = serde_json::from_str(&line).unwrap();
        launch["args"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|arg| arg.as_str().map(str::to_string))
            .collect()
    };
    let skip = "--dangerously-skip-permissions".to_string();
    assert!(!launched_with(None).contains(&skip));
    assert!(launched_with(Some(("skip_permissions", true))).contains(&skip));
}

#[test]
fn custom_proxy_is_passed_to_acp_process() {
    let dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let settings = AgentSettings {
        executable: Some(fake_agy_path()),
        proxy: ProxyConfig::Custom("http://127.0.0.1:7890".into()),
        ..AgentSettings::default()
    };

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            effort: Some("low".into()),
            settings,
            ..SessionStartOptions::default()
        })
        .expect("start session");
    let mut session = Session::new("gemini".into(), dir.path().to_path_buf());
    conn.send(UserInput {
        text: "echo-proxy".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert!(
        last_text(&session).contains("PROXY=http://127.0.0.1:7890"),
        "got: {}",
        last_text(&session)
    );
    conn.close();
}

fn last_text(session: &Session) -> String {
    session
        .entries
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

#[cfg(unix)]
fn write_wrapper(dir: &Path, name: &str, env_lines: &[(&str, &str)]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let script = dir.join(name);
    let mut body = String::from("#!/bin/sh\n");
    for (k, v) in env_lines {
        body.push_str(&format!("export {k}='{v}'\n"));
    }
    body.push_str(&format!("exec '{}' \"$@\"\n", fake_agy_path().display()));
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[test]
fn signed_out_probe_and_history_list_load_delete() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("state");
    let project_a = dir.path().join("proj-a");
    let project_b = dir.path().join("proj-b");
    std::fs::create_dir_all(&project_a).unwrap();
    std::fs::create_dir_all(&project_b).unwrap();
    std::fs::write(project_a.join("hello.txt"), "line 1\nline 2\nline 3\n").unwrap();

    // 1) Signed-out probe returns SignedOut with auth_methods and never hangs on fetch_limits.
    let unauth_cli = write_wrapper(dir.path(), "agy-unauth.sh", &[("FAKE_ACP_UNAUTH", "1")]);
    let factory = factory_with_fake_bridge();
    let unauth_settings = AgentSettings {
        executable: Some(unauth_cli),
        ..AgentSettings::default()
    };
    let status = factory.probe(&unauth_settings);
    assert!(
        matches!(status, AgentStatus::SignedOut { ref auth_methods, .. } if !auth_methods.is_empty()),
        "expected SignedOut, got {status:?}"
    );
    assert!(matches!(
        factory.fetch_limits(&unauth_settings),
        Err(AgentError::AuthRequired)
    ));

    // 2) Create two sessions in different projects, then verify `list_sessions` filters by cwd,
    // `load_session` replays full diffs for rollback, and `delete_session` removes the session.
    let state_str = state_dir.to_string_lossy().into_owned();
    let stateful_cli = write_wrapper(
        dir.path(),
        "agy-stateful.sh",
        &[("FAKE_ACP_STATE_DIR", &state_str)],
    );
    let settings = AgentSettings {
        executable: Some(stateful_cli),
        ..AgentSettings::default()
    };

    // Session in project A with an approved edit.
    let (conn_a, mut rx_a) = factory
        .start_session(SessionStartOptions {
            cwd: project_a.clone(),
            effort: Some("low".into()),
            settings: settings.clone(),
            ..SessionStartOptions::default()
        })
        .unwrap();
    let mut sess_a = Session::new("gemini".into(), project_a.clone());
    conn_a
        .send(UserInput {
            text: "edit-file".into(),
            ..UserInput::default()
        })
        .unwrap();
    drain_until(&mut rx_a, &mut sess_a, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let req_id = sess_a.pending[0].id.clone();
    conn_a
        .answer(
            &req_id,
            Answer::Allow {
                remember: Vec::new(),
            },
        )
        .unwrap();
    wait_idle(&mut rx_a, &mut sess_a);
    let sid_a = sess_a.info.session_id.clone().unwrap();
    conn_a.close();

    // Session in project B.
    let (conn_b, mut rx_b) = factory
        .start_session(SessionStartOptions {
            cwd: project_b.clone(),
            effort: Some("low".into()),
            settings: settings.clone(),
            ..SessionStartOptions::default()
        })
        .unwrap();
    let mut sess_b = Session::new("gemini".into(), project_b.clone());
    conn_b
        .send(UserInput {
            text: "hello b".into(),
            ..UserInput::default()
        })
        .unwrap();
    wait_idle(&mut rx_b, &mut sess_b);
    conn_b.close();

    // `list_sessions` for project A sees ONLY sid_a.
    let listed_a = factory.list_sessions(&settings, &project_a).unwrap();
    assert_eq!(listed_a.len(), 1);
    assert_eq!(listed_a[0].id, sid_a);

    // `load_session` replays user message, edit tool with full diff, and assistant reply.
    let loaded = factory.load_session(&settings, &project_a, &sid_a).unwrap();
    assert_eq!(loaded.status, Status::Idle);
    assert!(
        loaded
            .changed_file(&project_a.join("hello.txt"))
            .is_some_and(|f| f.original.as_deref() == Some("line 1\nline 2\nline 3\n")),
        "loaded session must preserve full-file diff for rollback"
    );

    // `delete_session` removes sid_a cleanly.
    factory
        .delete_session(&settings, &project_a, &sid_a)
        .unwrap();
    let after_delete = factory.list_sessions(&settings, &project_a).unwrap();
    assert!(after_delete.is_empty());
}

#[test]
fn queued_messages_during_handshake_and_turn_clear_when_handled() {
    let dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let settings = AgentSettings {
        executable: Some(fake_agy_path()),
        ..AgentSettings::default()
    };

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            effort: Some("low".into()),
            settings,
            ..SessionStartOptions::default()
        })
        .expect("start session");
    let mut session = Session::new("gemini".into(), dir.path().to_path_buf());

    // Two messages sent immediately (the second arrives while working / handshaking).
    let first = UserInput {
        text: "first hello".into(),
        ..UserInput::default()
    };
    let uuid1 = conn.send(first.clone()).expect("send first");
    assert!(uuid1.is_some());
    session.push_user(uuid1, &first);

    let second = UserInput {
        text: "second follow-up".into(),
        ..UserInput::default()
    };
    let uuid2 = conn.send(second.clone()).expect("send second");
    assert!(uuid2.is_some());
    session.push_user(uuid2, &second);

    wait_idle(&mut rx, &mut session);

    assert_eq!(session.status, Status::Idle);
    assert!(
        session
            .entries
            .iter()
            .all(|e| !matches!(&e.kind, EntryKind::User(user) if user.queued)),
        "no user message may stay visually queued after ACP finishes: {:?}",
        session.entries
    );
    conn.close();
}

#[test]
fn kill_reaps_the_child_of_an_agent_ignoring_stop() {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("child.pid");
    let settings = settings_for(dir.path()).0;
    let factory = factory_with_fake_bridge();
    let (conn, _events) = factory
        .start_session(SessionStartOptions {
            settings,
            cwd: dir.path().to_owned(),
            extra_env: vec![
                (
                    "FLUX_FAKE_CHILD_PID".into(),
                    path.to_string_lossy().into_owned(),
                ),
                ("FLUX_FAKE_CHILD_IN_GROUP".into(), "1".into()),
            ],
            ..Default::default()
        })
        .unwrap();
    conn.send(UserInput {
        text: "ignore-stop".into(),
        ..Default::default()
    })
    .unwrap();
    let deadline = Instant::now() + flux_platform::process::test_wait(Duration::from_secs(5));
    let pid = loop {
        if let Some(pid) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| s.parse().ok())
        {
            break pid;
        }
        assert!(Instant::now() < deadline, "fake did not start its child");
        std::thread::sleep(Duration::from_millis(20));
    };
    conn.interrupt().unwrap();
    assert!(flux_platform::process::alive(pid));
    conn.kill();
    let deadline = Instant::now() + flux_platform::process::test_wait(Duration::from_secs(2));
    while flux_platform::process::alive(pid) {
        assert!(Instant::now() < deadline, "child survived kill");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn stop_before_handshake_cancels_and_returns_to_idle() {
    let dir = tempfile::tempdir().unwrap();
    let (settings, mut extra_env) = settings_for(dir.path());
    extra_env.push(("FLUX_FAKE_INIT_DELAY".into(), "0.35".into()));
    let (conn, mut rx) = factory_with_fake_bridge()
        .start_session(SessionStartOptions {
            cwd: dir.path().to_owned(),
            settings,
            extra_env,
            ..Default::default()
        })
        .unwrap();
    let input = UserInput {
        text: "must never run".into(),
        ..Default::default()
    };
    let mut session = Session::new(conn.agent_id().clone(), dir.path().to_owned());
    session.push_user(conn.send(input.clone()).unwrap(), &input);
    conn.interrupt().unwrap();
    let mut ready = false;
    let mut idle = false;
    drain_until(&mut rx, &mut session, Duration::from_secs(2), |_, ev| {
        ready |= matches!(ev, AgentEvent::Ready { .. });
        idle |= matches!(ev, AgentEvent::Idle);
        assert!(!matches!(ev, AgentEvent::Working(_)));
        ready && idle
    });
    conn.close();
    assert!(!session.is_working());
}

/// A message for a conversation the agent doesn't know: the chat after it, and whether it was told
/// of a new conversation.
fn say_to_a_lost_conversation(may_be_unsaved: bool) -> (Session, bool) {
    let dir = tempfile::tempdir().unwrap();
    let (settings, mut extra_env) = settings_for(dir.path());
    extra_env.push(("FLUX_FAKE_INIT_DELAY".into(), "0.3".into()));
    let (conn, mut rx) = factory_with_fake_bridge()
        .start_session(SessionStartOptions {
            cwd: dir.path().to_owned(),
            settings,
            extra_env,
            session_id: Some("gone".into()),
            resume: true,
            may_be_unsaved,
            ..Default::default()
        })
        .unwrap();
    let input = UserInput {
        text: "still here".into(),
        ..Default::default()
    };
    let mut session = Session::new(conn.agent_id().clone(), dir.path().to_owned());
    session.push_user(conn.send(input.clone()).unwrap(), &input);
    let mut told = false;
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        told |= matches!(ev, AgentEvent::Notice(Notice::Info { level, .. })
            if level == "conversation_lost");
        matches!(ev, AgentEvent::TurnFinished(_) | AgentEvent::Idle)
    });
    conn.close();
    (session, told)
}

#[test]
fn a_message_for_a_lost_conversation_starts_a_new_one() {
    let (session, told) = say_to_a_lost_conversation(true);
    assert!(told);
    assert!(
        last_text(&session).contains("still here"),
        "the message was lost"
    );
    assert!(
        session
            .info
            .session_id
            .as_deref()
            .is_some_and(|id| id != "gone")
    );
}

#[test]
fn a_conversation_the_agent_has_saved_is_not_replaced() {
    let (session, told) = say_to_a_lost_conversation(false);
    assert!(!told);
    let answered = |entry: &Entry| matches!(entry.kind, EntryKind::Text { .. });
    assert!(!session.entries.iter().any(answered));
}
