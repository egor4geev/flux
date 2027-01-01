//! Codex asks before a tool of an MCP server that isn't marked as read-only; `fake/fake-codex.py` asks
//! as Codex CLI 0.178 does. Flux answers for its own tools, without a card of Codex.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_agent::{
    AgentEvent, AgentFactory, AgentSettings, EntryKind, Session, SessionStartOptions, ToolOutput,
    ToolSpec, UserInput,
};
use flux_codex::CodexFactory;
use flux_platform::process::test_wait;
use serde_json::json;

fn fake() -> PathBuf {
    let name = match cfg!(windows) {
        true => "fake-codex.cmd",
        false => "fake-codex.py",
    };
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fake")
        .join(name)
}

/// What the agent says after a turn in which it called `echo_tool`, and whether Flux ran the tool.
fn turn(mode: &str, read_only: bool, self_confirm: bool) -> (String, bool) {
    let dir = tempfile::tempdir().unwrap();
    let bridge = fake().to_string_lossy().into_owned();
    let (conn, mut events) = CodexFactory::new()
        .with_mcp_bridge(bridge, Vec::new())
        .start_session(SessionStartOptions {
            cwd: dir.path().to_owned(),
            mode: Some(mode.into()),
            mcp_tools: vec![ToolSpec {
                name: "echo_tool".into(),
                title: "Echo Tool".into(),
                description: "Echoes a message.".into(),
                input_schema: json!({ "type": "object", "properties": {} }),
                read_only,
                self_confirm,
            }],
            settings: AgentSettings {
                executable: Some(fake()),
                ..Default::default()
            },
            extra_env: vec![(
                "FAKE_CODEX_STATE_DIR".into(),
                dir.path().to_string_lossy().into_owned(),
            )],
            ..Default::default()
        })
        .unwrap();
    let mut session = Session::new("chatgpt".into(), dir.path().to_owned());
    let (mut ran, mut sent) = (false, false);
    let deadline = Instant::now() + test_wait(Duration::from_secs(20));
    loop {
        assert!(Instant::now() < deadline, "the turn didn't end");
        let Ok(event) = events.try_recv() else {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        };
        let ended = sent && matches!(event, AgentEvent::Idle);
        match &event {
            AgentEvent::Ready { .. } if !sent => {
                sent = true;
                conn.send(UserInput {
                    text: "call-mcp".into(),
                    ..Default::default()
                })
                .unwrap();
            }
            AgentEvent::McpToolCall { request_id, .. } => {
                ran = true;
                conn.answer_tool(request_id, ToolOutput::text("done"))
                    .unwrap();
            }
            AgentEvent::PendingRequest(card) => panic!("Codex asks the user: {card:?}"),
            _ => {}
        }
        session.apply_event(event);
        if ended {
            break;
        }
    }
    conn.close();
    let said = session.entries.iter().rev().find_map(|entry| {
        let EntryKind::Text { text, .. } = &entry.kind else {
            return None;
        };
        Some(text.clone())
    });
    (said.unwrap(), ran)
}

#[test]
fn tools_flux_answers_for_run_in_every_mode() {
    for mode in ["default", "plan", "accept-edits", "bypass-permissions"] {
        assert_eq!(turn(mode, false, true), ("mcp(1):done".into(), true));
    }
}

#[test]
fn a_tool_nobody_would_ask_about_is_refused() {
    let refused = "mcp(1):user rejected MCP tool call".to_owned();
    assert_eq!(turn("default", false, false), (refused, false));
    assert_eq!(turn("default", true, false), ("mcp(1):done".into(), true));
}
