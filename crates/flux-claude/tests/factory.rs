//! End-to-end tests of [`ClaudeFactory`] and [`ClaudeConnection`] through the
//! protocol-agnostic [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`] traits,
//! driven against `fake/fake-claude.py`.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use flux_agent::{
    AgentEvent, AgentFactory, AgentSettings, AgentStatus, Answer, PendingKind, Session,
    SessionStartOptions, Status, ToolOutput, ToolSpec, ToolState, UserInput,
};
use flux_claude::ClaudeFactory;
use futures::StreamExt;
use futures::executor::block_on;

fn fake_executable() -> Option<PathBuf> {
    let (python, script) = if cfg!(windows) {
        ("python", "fake/fake-claude.cmd")
    } else {
        ("python3", "fake/fake-claude.py")
    };
    let version = std::process::Command::new(python).arg("--version").output();
    if version.is_err() || cfg!(windows) && !version.is_ok_and(|out| out.status.success()) {
        return None;
    }
    Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(script))
}

fn settings_for(executable: PathBuf, fixture: &str) -> AgentSettings {
    AgentSettings {
        executable: Some(executable),
        extra_args: vec![
            format!("--fake-fixture={fixture}"),
            "--fake-delay-ms=0".into(),
        ],
        ..AgentSettings::default()
    }
}

#[test]
fn factory_probes_asks_and_fetches_limits() {
    let Some(exe) = fake_executable() else {
        return;
    };
    let factory = ClaudeFactory::new();
    assert_eq!(factory.descriptor().id.as_str(), "claude");
    assert!(factory.capabilities().edit_diff_before_accept);
    assert!(factory.capabilities().post_edit_diagnostics_hook);
    assert!(!factory.default_modes().is_empty());

    let settings = AgentSettings {
        executable: Some(exe),
        ..AgentSettings::default()
    };
    let status = factory.probe(&settings);
    assert!(matches!(status, AgentStatus::Ready { .. }), "{status:?}");

    let dir = tempfile::tempdir().unwrap();
    let answer = factory
        .ask(
            &settings,
            dir.path(),
            "Write a commit message",
            None,
            &AtomicBool::new(false),
        )
        .unwrap();
    assert!(answer.contains("Make the greeting friendlier"), "{answer}");

    let limits = factory.fetch_limits(&settings).unwrap();
    assert!(limits.is_some(), "expected limits from fake CLI");
}

#[test]
fn session_catalog_lists_models_and_commands() {
    let Some(exe) = fake_executable() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let catalog = ClaudeFactory::new()
        .session_catalog(&settings_for(exe, "a_text"), dir.path())
        .expect("the fake CLI answers initialize");
    assert_eq!(
        catalog.models.first().map(|model| model.id.as_str()),
        Some("default")
    );
    // The effort picker of a draft comes from the models' levels.
    assert!(catalog.models.iter().any(|model| !model.efforts.is_empty()));
    assert!(
        catalog
            .commands
            .iter()
            .any(|command| command.name == "compact")
    );
}

#[test]
fn factory_session_handles_questions_and_clean_exit() {
    let Some(exe) = fake_executable() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let factory = ClaudeFactory::new();
    let options = SessionStartOptions {
        cwd: dir.path().to_path_buf(),
        settings: settings_for(exe, "h_ask"),
        ..SessionStartOptions::default()
    };
    let (conn, mut events) = factory.start_session(options).unwrap();
    let mut session = Session::new(factory.descriptor().id.clone(), dir.path().to_path_buf());

    block_on(async {
        // Wait for Ready from initialize.
        while let Some(event) = events.next().await {
            let ready = matches!(event, AgentEvent::Ready { .. });
            session.apply_event(event);
            if ready {
                break;
            }
        }
        assert!(!session.commands.is_empty());

        let input = UserInput {
            text: "Ask me a color".into(),
            ..UserInput::default()
        };
        let uuid = conn.send(input.clone()).unwrap();
        session.push_user(uuid, &input);

        while let Some(event) = events.next().await {
            let pending = match &event {
                AgentEvent::PendingRequest(p) => Some(p.clone()),
                _ => None,
            };
            let done = matches!(event, AgentEvent::TurnFinished(_));
            session.apply_event(event);
            if let Some(p) = pending {
                let PendingKind::Questions(questions) = &p.kind else {
                    panic!("expected questions");
                };
                let answer = Answer::Answers(vec![(questions[0].question.clone(), "Green".into())]);
                conn.answer(&p.id, answer.clone()).unwrap();
                session.resolve(&p.id, &answer);
            }
            if done {
                break;
            }
        }
        conn.close();
        while let Some(event) = events.next().await {
            let exited = matches!(event, AgentEvent::Exited { .. });
            session.apply_event(event);
            if exited {
                break;
            }
        }
    });
    assert!(matches!(session.status, Status::Exited { code: Some(0) }));
}

#[test]
#[cfg_attr(
    windows,
    ignore = "hangs on Windows CI with the fake CLI under cmd.exe"
)]
fn factory_session_routes_mcp_tools_and_edit_hooks() {
    let Some(exe) = fake_executable() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let factory = ClaudeFactory::new();
    let options = SessionStartOptions {
        cwd: dir.path().to_path_buf(),
        mcp_tools: vec![ToolSpec {
            name: "get_diagnostics".into(),
            title: "Get Diagnostics".into(),
            description: "Problems.".into(),
            input_schema: serde_json::json!({ "type": "object" }),
            read_only: true,
            self_confirm: false,
        }],
        settings: settings_for(exe, "s_flux_tool"),
        ..SessionStartOptions::default()
    };
    let (conn, mut events) = factory.start_session(options).unwrap();
    let mut session = Session::new(factory.descriptor().id.clone(), dir.path().to_path_buf());
    let mut called = None;

    block_on(async {
        let input = UserInput {
            text: "What does the language server say?".into(),
            ..UserInput::default()
        };
        let uuid = conn.send(input.clone()).unwrap();
        session.push_user(uuid, &input);

        while let Some(event) = events.next().await {
            if let AgentEvent::McpToolCall {
                request_id,
                tool,
                tool_use_id,
                ..
            } = &event
            {
                assert_eq!(tool_use_id.as_deref(), Some("toolu_flux_diagnostics_1"));
                called = Some(tool.clone());
                conn.answer_tool(
                    request_id,
                    ToolOutput::text("src/main.rs:3:5: error: expected `;`"),
                )
                .unwrap();
            }
            let done = matches!(event, AgentEvent::TurnFinished(_));
            session.apply_event(event);
            if done {
                break;
            }
        }
        conn.close();
    });
    assert_eq!(called.as_deref(), Some("get_diagnostics"));
    let tool = session.tool("toolu_flux_diagnostics_1").unwrap();
    assert_eq!(tool.state, ToolState::Done);
    assert_eq!(
        tool.result.as_ref().unwrap().text,
        "src/main.rs:3:5: error: expected `;`"
    );
}

#[test]
fn kill_reaps_the_child_of_an_agent_ignoring_stop() {
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("child.pid");
    let Some(exe) = fake_executable() else { return };
    let settings = settings_for(exe, "a_text");
    let factory = ClaudeFactory::new();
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
fn stop_before_initialize_never_writes_the_prompt() {
    use std::time::{Duration, Instant};
    let Some(exe) = fake_executable() else { return };
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("inputs");
    let (conn, mut events) = ClaudeFactory::new()
        .start_session(SessionStartOptions {
            cwd: dir.path().to_owned(),
            settings: settings_for(exe, "a_text"),
            extra_env: vec![
                ("FLUX_FAKE_INIT_DELAY".into(), "0.35".into()),
                (
                    "FLUX_FAKE_CLAUDE_INPUT_LOG".into(),
                    log.to_string_lossy().into_owned(),
                ),
            ],
            ..Default::default()
        })
        .unwrap();
    conn.send(UserInput {
        text: "must never run".into(),
        ..Default::default()
    })
    .unwrap();
    conn.interrupt().unwrap();
    let deadline = Instant::now() + flux_platform::process::test_wait(Duration::from_secs(4));
    let mut idle = false;
    let mut ready = false;
    while !idle || !ready {
        assert!(!log.exists(), "wrote the cancelled prompt");
        assert!(Instant::now() < deadline);
        match events.try_recv() {
            Ok(AgentEvent::Ready { .. }) => ready = true,
            Ok(AgentEvent::Idle) => idle = true,
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    conn.close();
}

#[test]
fn stop_before_an_initialize_that_never_ends_leaves_the_turn_to_the_session() {
    use std::time::{Duration, Instant};
    let Some(exe) = fake_executable() else { return };
    let dir = tempfile::tempdir().unwrap();
    let (conn, mut events) = ClaudeFactory::new()
        .start_session(SessionStartOptions {
            cwd: dir.path().to_owned(),
            settings: settings_for(exe, "a_text"),
            extra_env: vec![("FLUX_FAKE_INIT_DELAY".into(), "60".into())],
            ..Default::default()
        })
        .unwrap();
    conn.send(UserInput {
        text: "must never run".into(),
        ..Default::default()
    })
    .unwrap();
    conn.interrupt().unwrap();
    conn.interrupt().unwrap();
    // A chat that looks free would send its next message to a process that never answers.
    let quiet = Instant::now() + Duration::from_millis(500);
    while Instant::now() < quiet {
        if let Ok(event) = events.try_recv() {
            assert!(!matches!(event, AgentEvent::Idle), "the chat looks free");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid = conn.pid().unwrap();
    conn.kill();
    let deadline = Instant::now() + flux_platform::process::test_wait(Duration::from_secs(5));
    while flux_platform::process::alive(pid) {
        assert!(Instant::now() < deadline, "the process survived kill");
        std::thread::sleep(Duration::from_millis(20));
    }
}
