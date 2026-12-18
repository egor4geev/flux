//! End-to-end integration tests for [`flux_codex::CodexFactory`] driven by `fake/fake-codex.py`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine;
use flux_agent::{
    AgentError, AgentEvent, AgentFactory, AgentSettings, AgentStatus, Answer, EntryKind,
    ImageAttachment, PendingKind, ProxyConfig, Session, SessionStartOptions, TaskStatus, ToolCall,
    ToolOutput, ToolSpec, ToolState, UserInput,
};
use flux_codex::CodexFactory;
use futures::channel::mpsc::UnboundedReceiver;
use serde_json::{Value, json};

const BLUE_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAIAAAD8GO2jAAAAKUlEQVR4nO3NQQkAAAgEsItiVJtrCh/CYP+lek5FIBAIBAKBQCAQfAkWnbJ8W5cinnUAAAAASUVORK5CYII=";

fn fake_codex_path() -> PathBuf {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fake");
    #[cfg(windows)]
    {
        base.join("fake-codex.cmd")
    }
    #[cfg(not(windows))]
    {
        base.join("fake-codex.py")
    }
}

fn factory_with_fake_bridge() -> CodexFactory {
    let fake = fake_codex_path().to_string_lossy().into_owned();
    CodexFactory::new().with_mcp_bridge(fake, Vec::new())
}

fn settings_for(state_dir: &Path) -> (AgentSettings, Vec<(String, String)>) {
    let settings = AgentSettings {
        executable: Some(fake_codex_path()),
        ..AgentSettings::default()
    };
    let env = vec![(
        "FAKE_CODEX_STATE_DIR".to_string(),
        state_dir.to_string_lossy().into_owned(),
    )];
    (settings, env)
}

#[cfg(unix)]
fn settings_with_saved_state(state_dir: &Path) -> AgentSettings {
    use std::os::unix::fs::PermissionsExt;

    let wrapper = state_dir.join("codex-state.sh");
    fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nexport FAKE_CODEX_STATE_DIR=\"{}\"\nexec \"{}\" \"$@\"\n",
            state_dir.display(),
            fake_codex_path().display()
        ),
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    AgentSettings {
        executable: Some(wrapper),
        ..AgentSettings::default()
    }
}

fn drain_until(
    rx: &mut UnboundedReceiver<AgentEvent>,
    session: &mut Session,
    timeout: Duration,
    mut stop: impl FnMut(&Session, &AgentEvent) -> bool,
) {
    let deadline = Instant::now() + flux_platform::process::test_wait(timeout);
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
                    "timed out waiting for expected Codex event; status={:?}, entries={}, pending={}",
                    session.status,
                    session.entries.len(),
                    session.pending.len()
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
fn probe_catalog_limits_commands_and_one_shot_ask() {
    let dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let settings = AgentSettings {
        executable: Some(fake_codex_path()),
        proxy: ProxyConfig::Custom("http://127.0.0.1:8899".into()),
        ..AgentSettings::default()
    };

    // Descriptor and route check.
    assert_eq!(factory.descriptor().id.as_str(), "chatgpt");
    assert_eq!(factory.descriptor().name, "ChatGPT");
    assert_eq!(factory.descriptor().cli_label, "Codex CLI");
    assert_eq!(
        factory.effective_route(&settings),
        flux_agent::RouteKey::Proxy("http://127.0.0.1:8899".into())
    );

    // Login and terminal resume commands carry proxy env.
    let login = factory.login_command(&settings).expect("login command");
    assert_eq!(login.args, vec!["login"]);
    assert!(
        login
            .env
            .iter()
            .any(|(k, v)| k == "HTTPS_PROXY" && v == "http://127.0.0.1:8899")
    );

    let resume = factory
        .terminal_resume_command(&settings, dir.path(), Some("thread-42"))
        .expect("resume command");
    assert_eq!(resume.args, vec!["resume", "thread-42"]);
    let fresh = factory
        .terminal_resume_command(&settings, dir.path(), None)
        .expect("fresh command");
    assert!(fresh.args.is_empty());

    // Probe: paginated models, hidden model excluded, account email & ChatGPT Plus tier.
    let status = factory.probe(&settings);
    let AgentStatus::Ready {
        version,
        account,
        tier,
        models,
        modes,
        efforts,
        ..
    } = status
    else {
        panic!("expected Ready, got {status:?}");
    };
    assert_eq!(version, "0.178.0");
    assert_eq!(account.as_deref(), Some("tester@example.com"));
    assert_eq!(tier.as_deref(), Some("ChatGPT Plus"));
    assert_eq!(models.len(), 2);
    assert!(models.iter().any(|m| m.id == "gpt-6.3-astra"));
    assert!(models.iter().any(|m| m.id == "gpt-6.3-mini"));
    assert!(!models.iter().any(|m| m.id == "internal-hidden"));
    assert_eq!(modes.len(), 4);
    assert_eq!(
        efforts.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        [
            "low",
            "medium",
            "high",
            "xhigh",
            "max",
            "ultra",
            "persistent"
        ]
    );

    // Session catalog: models + enabled skills + default model.
    let catalog = factory
        .session_catalog(&settings, dir.path())
        .expect("session catalog");
    assert_eq!(catalog.default_model.as_deref(), Some("gpt-6.3-astra"));
    assert_eq!(catalog.commands.len(), 1);
    assert_eq!(catalog.commands[0].name, "review-pr");

    // Standalone rate limits.
    let limits = factory
        .fetch_limits(&settings)
        .expect("fetch_limits")
        .expect("some limits");
    assert!((limits.five_hour.unwrap().utilization - 0.24).abs() < 0.01);
    assert!((limits.seven_day.unwrap().utilization - 0.61).abs() < 0.01);

    // One-shot ask runs on an ephemeral thread and returns trimmed text.
    let stop = AtomicBool::new(false);
    let answer = factory
        .ask(
            &settings,
            dir.path(),
            "Summarize diff",
            Some("gpt-6.3-mini"),
            &stop,
        )
        .expect("ask");
    assert_eq!(answer, "Echo: Summarize diff");

    // Pre-cancelled ask stops immediately.
    stop.store(true, Ordering::Relaxed);
    let err = factory
        .ask(&settings, dir.path(), "Never run", None, &stop)
        .unwrap_err();
    assert!(matches!(err, AgentError::Stopped));
}

// `CodexCli::locate` falls back to PATH, so a bogus path can't prove Missing here: SignedOut is
// checked via logout with a wrapper script that injects FAKE_CODEX_STATE_DIR (a Unix shell script).
#[cfg(unix)]
#[test]
fn signed_out_account_is_not_treated_as_ready_and_logout_works() {
    use std::os::unix::fs::PermissionsExt;

    let state = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let wrapper = state.path().join("codex-wrap.sh");
    let script = format!(
        "#!/bin/sh\nexport FAKE_CODEX_STATE_DIR=\"{}\"\nexec \"{}\" \"$@\"\n",
        state.path().display(),
        fake_codex_path().display()
    );
    fs::write(&wrapper, script).unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let settings = AgentSettings {
        executable: Some(wrapper),
        ..AgentSettings::default()
    };

    assert!(factory.probe(&settings).is_ready());
    factory.logout(&settings).expect("logout");
    let status = factory.probe(&settings);
    assert!(
        matches!(status, AgentStatus::SignedOut { .. }),
        "got {status:?}"
    );
    assert!(matches!(
        factory.fetch_limits(&settings),
        Err(AgentError::AuthRequired)
    ));
}

#[test]
fn live_session_streams_vision_renames_and_replays_paginated_history() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(state_dir.path());

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            settings: settings.clone(),
            extra_env: extra_env.clone(),
            ..SessionStartOptions::default()
        })
        .expect("start_session");

    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());

    // Queue a vision prompt and a rename BEFORE handshake finishes (lazy-start queue!).
    let png = base64::engine::general_purpose::STANDARD
        .decode(BLUE_PNG_B64)
        .unwrap();
    let input = UserInput {
        text: "What color is this?".into(),
        images: vec![ImageAttachment {
            media_type: "image/png".into(),
            data: png.into(),
        }],
        priority: None,
    };
    let uuid = conn.send(input.clone()).expect("queued send");
    session.push_user(uuid, &input);
    conn.rename("Blue square check").expect("queued rename");

    // Rename runs on its own thread and can finish on either side of turn/idle.
    let mut idle = false;
    let mut renamed = false;
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        idle |= matches!(ev, AgentEvent::Idle);
        renamed |= matches!(ev, AgentEvent::TitleUpdated(title) if title == "Blue square check");
        idle && renamed
    });
    assert!(session.info.session_id.is_some(), "session_id");
    assert_eq!(session.info.title.as_deref(), Some("Blue square check"));
    assert_eq!(
        session.context,
        Some(flux_agent::ContextUsage {
            used: 1200,
            max: 258400
        })
    );

    // Verify `agentMessage` repeated in `turn/completed` was deduplicated to exactly 1 entry.
    let texts: Vec<&str> = session
        .entries
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["Blue"]);

    // Second turn so paginated `thread/turns/list` spans multiple pages!
    let input2 = UserInput {
        text: "Second turn".into(),
        images: Vec::new(),
        priority: None,
    };
    let uuid2 = conn.send(input2.clone()).expect("second send");
    session.push_user(uuid2, &input2);
    wait_idle(&mut rx, &mut session);

    conn.close();

    // Check `list_sessions`, paginated `load_session`, and `delete_session` against persisted
    // state via a wrapper script that exports `FAKE_CODEX_STATE_DIR`.
    #[cfg(unix)]
    {
        let session_id = session.info.session_id.clone().expect("session_id");
        let state_settings = settings_with_saved_state(state_dir.path());

        let listed = factory
            .list_sessions(&state_settings, dir.path())
            .expect("list_sessions");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, session_id);
        assert_eq!(listed[0].title, "Blue square check");
        assert_eq!(listed[0].branch.as_deref(), Some("feature/chatgpt"));

        let loaded = factory
            .load_session(&state_settings, dir.path(), &session_id)
            .expect("load_session");
        assert_eq!(loaded.info.title.as_deref(), Some("Blue square check"));
        let replayed_users: Vec<&str> = loaded
            .entries
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::User(u) => Some(u.text.as_str()),
                _ => None,
            })
            .collect();
        // Ascending chronological order across both paginated turns!
        assert_eq!(replayed_users, vec!["What color is this?", "Second turn"]);
        let replayed_texts: Vec<&str> = loaded
            .entries
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(replayed_texts, vec!["Blue", "Echo: Second turn"]);
        let turn_positions: Vec<_> = loaded
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| match &entry.kind {
                EntryKind::TurnEnd(summary) => Some((index, summary.duration)),
                _ => None,
            })
            .collect();
        assert_eq!(
            turn_positions,
            vec![
                (2, Duration::from_millis(42)),
                (5, Duration::from_millis(42))
            ]
        );

        factory
            .delete_session(&state_settings, dir.path(), &session_id)
            .expect("delete_session");
        let after_delete = factory
            .list_sessions(&state_settings, dir.path())
            .expect("list_sessions after delete");
        assert!(after_delete.is_empty());
    }
}

#[test]
fn file_change_approvals_reconstruct_all_four_diffs_and_ignore_declined() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(state_dir.path());

    // Prepare initial files on disk.
    let edit_p = dir.path().join("edit.txt");
    let old_p = dir.path().join("old.txt");
    let new_p = dir.path().join("new.txt");
    let del_p = dir.path().join("remove.txt");
    let add_p = dir.path().join("add.txt");
    fs::write(&edit_p, "alpha\nмир 🌊\nomega\n").unwrap();
    fs::write(&old_p, "move me\n").unwrap();
    fs::write(&del_p, "gone\n").unwrap();

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start_session");
    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Ready { .. })
    });

    // 1. Decline first: disk stays untouched, zero FileDiffs recorded despite proposed patch.
    let decline_input = UserInput {
        text: "edit-all".into(),
        ..UserInput::default()
    };
    conn.send(decline_input.clone()).unwrap();
    session.push_user(None, &decline_input);

    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let req_id = session.pending[0].id.clone();
    conn.answer(
        &req_id,
        Answer::Deny {
            message: "not yet".into(),
            interrupt: false,
        },
    )
    .unwrap();
    wait_idle(&mut rx, &mut session);

    assert!(session.changed_files.is_empty());
    assert!(!add_p.exists());
    assert_eq!(
        fs::read_to_string(&edit_p).unwrap(),
        "alpha\nмир 🌊\nomega\n"
    );

    // 2. Accept second time: all 4 changes apply and reverse-reconstruct 5 FileDiffs (add, edit,
    //    old removed + new added for rename, delete).
    let accept_input = UserInput {
        text: "edit-all".into(),
        ..UserInput::default()
    };
    conn.send(accept_input.clone()).unwrap();
    session.push_user(None, &accept_input);

    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let req_id2 = session.pending[0].id.clone();
    conn.answer(&req_id2, Answer::Allow { remember: vec![] })
        .unwrap();
    wait_idle(&mut rx, &mut session);

    assert!(add_p.exists());
    assert!(!old_p.exists());
    assert!(new_p.exists());
    assert!(!del_p.exists());
    assert_eq!(session.changed_files.len(), 5);

    let turn_end = session
        .entries
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::TurnEnd(_)))
        .unwrap()
        .id;
    let restores = session.turn_restores(turn_end);
    assert_eq!(restores.len(), 5);
    assert_eq!(
        restores
            .iter()
            .find(|r| r.path == edit_p)
            .unwrap()
            .before
            .as_deref(),
        Some("alpha\nмир 🌊\nomega\n")
    );
    assert_eq!(
        restores
            .iter()
            .find(|r| r.path == old_p)
            .unwrap()
            .before
            .as_deref(),
        Some("move me\n")
    );
    assert_eq!(
        restores.iter().find(|r| r.path == new_p).unwrap().before,
        None
    );
    assert_eq!(
        restores
            .iter()
            .find(|r| r.path == del_p)
            .unwrap()
            .before
            .as_deref(),
        Some("gone\n")
    );

    conn.close();

    #[cfg(unix)]
    {
        let loaded = factory
            .load_session(
                &settings_with_saved_state(state_dir.path()),
                dir.path(),
                session.info.session_id.as_deref().unwrap(),
            )
            .expect("load_session");
        let ends: Vec<_> = loaded
            .entries
            .iter()
            .filter(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
            .map(|entry| entry.id)
            .collect();
        assert_eq!(ends.len(), 2);
        assert!(loaded.turn_changes(ends[0]).is_empty());
        assert!(loaded.turn_restores(ends[0]).is_empty());
        assert_eq!(loaded.turn_changes(ends[1]), session.turn_changes(turn_end));
        assert_eq!(loaded.turn_restores(ends[1]), restores);
    }
}

/// In «Ask» mode an approved command runs outside the sandbox: what it writes reaches the
/// session's changed files, so the turn's «Done» card and rollback know it.
#[cfg(unix)]
#[test]
fn an_approved_command_s_file_writes_join_the_turn_s_changes() {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .output()
            .unwrap()
            .status;
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    fs::write(dir.path().join("counter.txt"), "value = 10\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "init"]);

    let state_dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(state_dir.path());
    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start_session");
    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Ready { .. })
    });

    conn.send(UserInput {
        text: "run-cmd-write".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let pending = session.pending[0].clone();
    conn.answer(&pending.id, Answer::Allow { remember: vec![] })
        .unwrap();
    wait_idle(&mut rx, &mut session);

    let changed = session
        .changed_files
        .iter()
        .find(|file| file.path.ends_with("counter.txt"))
        .expect("the command's write is a change of the turn");
    assert_eq!(changed.original.as_deref(), Some("value = 10\n"));
    assert_eq!(
        fs::read_to_string(dir.path().join("counter.txt")).unwrap(),
        "value = 10\nvalue = 20\n"
    );
    conn.close();
}

#[test]
fn command_permissions_questions_plan_images_subagents_and_modes() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(state_dir.path());

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start_session");
    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Ready { .. })
    });

    // 1. Command approval with availableDecisions -> acceptWithExecpolicyAmendment.
    conn.send(UserInput {
        text: "run-cmd".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let cmd_pending = session.pending[0].clone();
    assert!(cmd_pending.permission_options.len() >= 3);
    let amend_opt = cmd_pending
        .permission_options
        .iter()
        .find(|o| o.option_id.starts_with("execpolicy-"))
        .expect("execpolicy option");
    conn.answer(
        &cmd_pending.id,
        Answer::ChooseOption {
            option_id: amend_opt.option_id.clone(),
        },
    )
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert!(session.entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Tool(t) if t.name == "Bash" && t.state == ToolState::Done
            && t.result.as_ref().is_some_and(|r| r.text == "flux-approval")
    )));

    // 2. Separate scoped permissions grant (must grant scope="turn", never persistent).
    conn.send(UserInput {
        text: "ask-perm".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let perm_pending = session.pending[0].clone();
    assert_eq!(perm_pending.tool, "Permissions");
    conn.answer(&perm_pending.id, Answer::Allow { remember: vec![] })
        .unwrap();
    wait_idle(&mut rx, &mut session);
    assert!(session.entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Text { text, .. } if text == "perm:True:turn"
    )));

    // 3. Interactive question + plan + tasks.
    conn.send(UserInput {
        text: "ask-question".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::PendingRequest(_))
    });
    let q_pending = session.pending[0].clone();
    let PendingKind::Questions(ref qs) = q_pending.kind else {
        panic!("expected Questions");
    };
    conn.answer(
        &q_pending.id,
        Answer::Answers(vec![(
            qs[0].question.clone(),
            qs[0].options[0].label.clone(),
        )]),
    )
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert_eq!(session.tasks.len(), 2);
    assert_eq!(session.tasks[0].status, TaskStatus::Completed);
    assert_eq!(session.tasks[1].status, TaskStatus::InProgress);
    assert!(session.entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Text { text, .. } if text.contains("English (Recommended)")
    )));

    // 4. Image generation (inline base64 PNG -> ToolCall::ImageGeneration + ToolResult.images).
    conn.send(UserInput {
        text: "gen-image".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    let img_tool = session
        .entries
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Tool(t) if matches!(t.call, ToolCall::ImageGeneration { .. }) => Some(t),
            _ => None,
        })
        .expect("image generation tool entry");
    assert_eq!(img_tool.state, ToolState::Done);
    let img_res = img_tool.result.as_ref().unwrap();
    assert_eq!(img_res.images.len(), 1);
    assert_eq!(img_res.images[0].media_type, "image/png");

    // 5. Image generation with `fileId`-only (missing inline bytes) degrades gracefully.
    conn.send(UserInput {
        text: "gen-image-fileid".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    assert!(session.entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Tool(t) if matches!(t.call, ToolCall::ImageGeneration { .. })
            && t.result.as_ref().is_some_and(|r| r.images.is_empty() && r.text.contains("unavailable"))
    )));

    // 6. Subagent correlation + child message nested inside subagent tool.
    conn.send(UserInput {
        text: "subagent".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    let subagent_tool = session
        .entries
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Tool(t) if matches!(t.call, ToolCall::Subagent { .. }) => Some(t),
            _ => None,
        })
        .expect("subagent tool");
    assert_eq!(subagent_tool.state, ToolState::Done);
    assert!(subagent_tool.children.iter().any(|c| matches!(
        &c.kind,
        EntryKind::Text { text, .. } if text == "CHILD_OK"
    )));

    // 7. Live mode, model, and effort switching without restarting process.
    conn.set_mode("bypass-permissions").unwrap();
    conn.set_model(Some("gpt-6.3-mini")).unwrap();
    conn.set_effort(Some("high")).unwrap();
    conn.send(UserInput {
        text: "check-policy".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    let last_policy_text = session
        .entries
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Text { text, .. } if text.starts_with('{') => Some(text.clone()),
            _ => None,
        })
        .unwrap();
    let parsed: Value = serde_json::from_str(&last_policy_text).unwrap();
    assert_eq!(parsed["approvalPolicy"], "never");
    assert_eq!(parsed["model"], "gpt-6.3-mini");
    assert_eq!(parsed["effort"], "high");

    // Switching back to Plan enforces readOnly + untrusted on the very next turn.
    conn.set_mode("plan").unwrap();
    conn.send(UserInput {
        text: "check-policy".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);
    let plan_policy_text = session
        .entries
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            EntryKind::Text { text, .. } if text.starts_with('{') => Some(text.clone()),
            _ => None,
        })
        .unwrap();
    let parsed_plan: Value = serde_json::from_str(&plan_policy_text).unwrap();
    assert_eq!(parsed_plan["approvalPolicy"], "untrusted");
    assert_eq!(parsed_plan["sandboxType"], "readOnly");

    conn.close();
}

#[test]
fn mid_turn_steer_and_interrupt_work() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let factory = factory_with_fake_bridge();
    let (settings, extra_env) = settings_for(state_dir.path());

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start_session");
    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Ready { .. })
    });

    // 1. Mid-turn steer.
    conn.send(UserInput {
        text: "slow-steer".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Working(_))
    });
    let steer_input = UserInput {
        text: "use one word".into(),
        ..UserInput::default()
    };
    let steer_uuid = conn.send(steer_input.clone()).unwrap();
    session.push_user(steer_uuid, &steer_input);
    wait_idle(&mut rx, &mut session);
    assert!(session.entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Text { text, .. } if text == "steered:use one word"
    )));

    // 2. Interrupt an active turn.
    conn.send(UserInput {
        text: "slow-steer".into(),
        ..UserInput::default()
    })
    .unwrap();
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Working(_))
    });
    conn.interrupt().unwrap();
    wait_idle(&mut rx, &mut session);
    assert!(
        session
            .entries
            .iter()
            .any(|e| matches!(&e.kind, EntryKind::Notice(flux_agent::Notice::Interrupted)))
    );

    conn.close();
}

#[test]
fn mcp_bridge_delivers_flux_tools_and_images_without_leaking_token_to_argv() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let log_file = dir.path().join("launch.log");
    let factory = factory_with_fake_bridge();
    let (mut settings, mut extra_env) = settings_for(state_dir.path());
    settings.proxy = ProxyConfig::Custom("http://127.0.0.1:7890".into());
    extra_env.push((
        "FAKE_CODEX_LOG".into(),
        log_file.to_string_lossy().into_owned(),
    ));

    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            mcp_tools: vec![ToolSpec {
                name: "echo_tool".into(),
                title: "Echo Tool".into(),
                description: "Echoes a message.".into(),
                input_schema: json!({"type": "object", "properties": {"msg": {"type": "string"}}}),
                read_only: true,
                self_confirm: false,
            }],
            settings,
            extra_env,
            ..SessionStartOptions::default()
        })
        .expect("start_session");
    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Ready { .. })
    });

    conn.send(UserInput {
        text: "call-mcp".into(),
        ..UserInput::default()
    })
    .unwrap();

    let mut mcp_request_id = None;
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        if let AgentEvent::McpToolCall {
            request_id,
            tool,
            arguments,
            ..
        } = ev
        {
            assert_eq!(tool, "echo_tool");
            assert_eq!(arguments["msg"], "hello-bridge");
            mcp_request_id = Some(request_id.clone());
            true
        } else {
            false
        }
    });

    let png = base64::engine::general_purpose::STANDARD
        .decode(BLUE_PNG_B64)
        .unwrap();
    conn.answer_tool(
        &mcp_request_id.unwrap(),
        ToolOutput {
            text: "bridge-reply-ok".into(),
            is_error: false,
            images: vec![ImageAttachment {
                media_type: "image/png".into(),
                data: png.into(),
            }],
        },
    )
    .expect("answer_tool");

    wait_idle(&mut rx, &mut session);
    assert!(session.entries.iter().any(|e| matches!(
        &e.kind,
        EntryKind::Text { text, .. } if text == "mcp(1):bridge-reply-ok"
    )));
    let mcp_tool = session
        .entries
        .iter()
        .find_map(|e| match &e.kind {
            EntryKind::Tool(t) if matches!(t.call, ToolCall::Mcp { .. }) => Some(t),
            _ => None,
        })
        .expect("mcp tool entry");
    assert_eq!(mcp_tool.result.as_ref().unwrap().images.len(), 1);

    // Verify proxy env reached `codex app-server` and NO secret token ever appeared in argv!
    let log_text = fs::read_to_string(&log_file).unwrap();
    let rec: Value = serde_json::from_str(log_text.lines().next().unwrap()).unwrap();
    assert_eq!(rec["HTTPS_PROXY"], "http://127.0.0.1:7890");
    assert_eq!(rec["ALL_PROXY"], "http://127.0.0.1:7890");
    assert!(!log_text.contains("FLUX_MCP_TOKEN"));

    conn.close();
}

/// A hidden session (ADR-046): ephemeral thread with disk writers switched off, databases and
/// logs in a private directory that is gone after close, crashed sessions' leftovers swept.
#[test]
fn hidden_session_keeps_state_in_a_private_dir_removed_on_close() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let private_root = tempfile::tempdir().unwrap();
    let log_file = dir.path().join("launch.log");
    // A session directory left by a Flux that is gone.
    let crashed = private_root.path().join(format!("{}-1-1", u32::MAX - 1));
    fs::create_dir_all(crashed.join("sqlite")).unwrap();

    let factory = factory_with_fake_bridge().with_private_root(private_root.path());
    let (settings, mut extra_env) = settings_for(state_dir.path());
    extra_env.push((
        "FAKE_CODEX_LOG".into(),
        log_file.to_string_lossy().into_owned(),
    ));
    let (conn, mut rx) = factory
        .start_session(SessionStartOptions {
            cwd: dir.path().to_path_buf(),
            settings,
            extra_env,
            strip_user_extra_args: true,
            ephemeral: true,
            ..SessionStartOptions::default()
        })
        .expect("start_session");
    assert!(!crashed.exists(), "crashed session leftovers are swept");
    let mut session = Session::new("chatgpt".into(), dir.path().to_path_buf());
    drain_until(&mut rx, &mut session, Duration::from_secs(10), |_, ev| {
        matches!(ev, AgentEvent::Ready { .. })
    });
    conn.send(UserInput {
        text: "hello".into(),
        ..UserInput::default()
    })
    .unwrap();
    wait_idle(&mut rx, &mut session);

    let session_dirs: Vec<PathBuf> = fs::read_dir(private_root.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert_eq!(session_dirs.len(), 1);
    let private_dir = session_dirs[0].clone();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&private_dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    let thread_id = fs::read_to_string(private_dir.join("thread")).unwrap();
    assert_eq!(session.info.session_id.as_deref(), Some(thread_id.as_str()));

    let log_text = fs::read_to_string(&log_file).unwrap();
    let records: Vec<Value> = log_text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let launch = records.iter().find(|r| r.get("argv").is_some()).unwrap();
    let sqlite_home = private_dir.join("sqlite");
    assert_eq!(
        launch["CODEX_SQLITE_HOME"],
        sqlite_home.to_string_lossy().as_ref()
    );
    let argv: Vec<&str> = launch["argv"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let joined = argv.join(" ");
    for feature in [
        "memories",
        "memory_tool",
        "shell_snapshot",
        "image_generation",
    ] {
        assert!(joined.contains(&format!("--disable {feature}")), "{joined}");
    }
    // A TOML string: on Windows the path's backslashes come escaped.
    let sqlite_value = Value::String(sqlite_home.to_string_lossy().into_owned());
    assert!(
        joined.contains(&format!("sqlite_home={sqlite_value}")),
        "{joined}"
    );
    assert!(joined.contains("log_dir="));
    let start = records
        .iter()
        .find_map(|r| r.get("thread_start"))
        .expect("thread/start logged");
    assert_eq!(start["ephemeral"], true);
    let config = &start["config"];
    assert!(config.get("features").is_none(), "{config}");
    assert_eq!(config["features.shell_snapshot"], false);
    assert_eq!(config["features.memories"], false);
    assert_eq!(config["features.memory_tool"], false);
    assert_eq!(config["features.image_generation"], false);
    assert_eq!(config["memories.generate_memories"], false);
    assert_eq!(config["history.persistence"], "none");

    conn.close();
    assert!(!private_dir.exists(), "private dir removed on close");
}

/// Offline check against the real installed `codex` binary in a disposable `CODEX_HOME`.
/// Run manually with `cargo test -p flux-codex --test factory -- --ignored --nocapture`.
#[test]
#[ignore]
#[cfg(unix)]
fn real_codex_signed_out_probe_in_isolated_home() {
    use std::os::unix::fs::PermissionsExt;

    let Some(cli) = flux_codex::CodexCli::locate(None) else {
        panic!("codex CLI not found on PATH or standard directories");
    };
    let tmp = tempfile::tempdir().unwrap();
    let wrapper = tmp.path().join("codex-isolated.sh");
    fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nexport CODEX_HOME=\"{}\"\nexec \"{}\" \"$@\"\n",
            tmp.path().display(),
            cli.path.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();

    let factory = CodexFactory::new();
    let settings = AgentSettings {
        executable: Some(wrapper),
        ..AgentSettings::default()
    };
    let status = factory.probe(&settings);
    match status {
        AgentStatus::SignedOut {
            version: Some(ver),
            auth_methods,
            ..
        } => {
            assert!(!ver.is_empty());
            assert!(!auth_methods.is_empty());
        }
        other => panic!("expected SignedOut against isolated CODEX_HOME, got {other:?}"),
    }
    assert!(matches!(
        factory.fetch_limits(&settings),
        Err(AgentError::AuthRequired)
    ));
    assert!(factory.session_catalog(&settings, tmp.path()).is_none());
}
