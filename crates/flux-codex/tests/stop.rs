//! Stop at every moment of a turn: before Codex runs, before the turn has a number, while the turn
//! runs, when `turn/interrupt` fails, and when only ending the process helps.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_agent::{
    AgentConnection, AgentEvent, AgentFactory, AgentSettings, EntryKind, Notice, Session,
    SessionStartOptions, UserInput,
};
use flux_codex::CodexFactory;
use flux_platform::process::{alive, test_wait};
use futures::channel::mpsc::UnboundedReceiver;

struct Live {
    dir: tempfile::TempDir,
    conn: Box<dyn AgentConnection>,
    events: UnboundedReceiver<AgentEvent>,
    session: Session,
}

fn fake() -> PathBuf {
    let name = if cfg!(windows) {
        "fake-codex.cmd"
    } else {
        "fake-codex.py"
    };
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fake")
        .join(name)
}

fn start(dir: tempfile::TempDir, env: &[(&str, &str)], resume: Option<String>) -> Live {
    start_as(dir, env, resume, true)
}

fn start_as(
    dir: tempfile::TempDir,
    env: &[(&str, &str)],
    resume: Option<String>,
    may_be_unsaved: bool,
) -> Live {
    let mut extra_env = vec![("FAKE_CODEX_STATE_DIR".to_string(), text(dir.path()))];
    extra_env.extend(env.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let (conn, events) = CodexFactory::new()
        .start_session(SessionStartOptions {
            cwd: dir.path().to_owned(),
            settings: AgentSettings {
                executable: Some(fake()),
                ..Default::default()
            },
            extra_env,
            resume: resume.is_some(),
            may_be_unsaved,
            session_id: resume,
            ..Default::default()
        })
        .unwrap();
    let session = Session::new("chatgpt".into(), dir.path().to_owned());
    Live {
        dir,
        conn,
        events,
        session,
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn wait_for(what: &str, seconds: u64, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + test_wait(Duration::from_secs(seconds));
    while !done() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Live {
    fn say(&mut self, words: &str) {
        let input = UserInput {
            text: words.into(),
            ..Default::default()
        };
        let uuid = self.conn.send(input.clone()).unwrap();
        self.session.push_user(uuid, &input);
    }

    /// Takes events in until one of `kind` came.
    fn until(&mut self, what: &str, seconds: u64, kind: impl Fn(&AgentEvent) -> bool) {
        let (events, session) = (&mut self.events, &mut self.session);
        wait_for(what, seconds, || {
            let Ok(event) = events.try_recv() else {
                return false;
            };
            let found = kind(&event);
            session.apply_event(event);
            found
        });
    }

    fn until_idle(&mut self) {
        self.until("idle", 10, |event| matches!(event, AgentEvent::Idle));
    }

    fn interrupted(&self) -> bool {
        let noted = |entry: &flux_agent::Entry| {
            matches!(entry.kind, EntryKind::Notice(Notice::Interrupted))
        };
        self.session.entries.iter().any(noted)
    }

    fn said(&self, words: &str) -> bool {
        self.session.entries.iter().any(
            |entry| matches!(&entry.kind, EntryKind::Text { text, .. } if text.contains(words)),
        )
    }
}

#[test]
fn stop_before_the_turn_has_a_number_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("starting");
    let mut live = start(dir, &[("FAKE_CODEX_DELAY_START", "1")], None);
    live.say("slow-steer");
    wait_for("turn/start", 10, || marker.exists());
    live.conn.interrupt().unwrap();
    std::fs::remove_file(marker).unwrap();
    live.until_idle();
    assert!(live.interrupted(), "the turn ran to its end");
    assert!(!live.said("steered"));
    live.conn.close();
}

fn stop_with_a_failing_interrupt(failure: &str) {
    let env = [("FAKE_CODEX_INTERRUPT_FAILURE", failure)];
    let mut live = start(tempfile::tempdir().unwrap(), &env, None);
    live.say("slow-steer");
    live.until("turn/started", 10, |event| {
        matches!(event, AgentEvent::Working(_))
    });
    live.conn.interrupt().unwrap();
    live.until_idle();
    assert!(live.interrupted(), "the interrupt was lost");
    live.conn.close();
}

#[test]
fn a_refused_interrupt_is_sent_again() {
    stop_with_a_failing_interrupt("error");
}

#[test]
fn an_unanswered_interrupt_is_sent_again() {
    stop_with_a_failing_interrupt("timeout");
}

#[test]
fn stop_before_the_handshake_cancels_the_message() {
    let env = [("FLUX_FAKE_INIT_DELAY", "0.4")];
    let mut live = start(tempfile::tempdir().unwrap(), &env, None);
    live.say("must never run");
    live.conn.interrupt().unwrap();
    live.until_idle();
    assert!(live.interrupted() && !live.session.is_working());
    // The next message is the only one Codex sees.
    live.say("hello");
    live.until_idle();
    assert!(live.said("Echo: hello") && !live.said("must never run"));
    live.conn.close();
}

#[test]
fn a_new_message_after_stop_gets_a_turn_of_its_own() {
    let mut live = start(tempfile::tempdir().unwrap(), &[], None);
    live.say("slow-steer");
    live.until("turn/started", 10, |event| {
        matches!(event, AgentEvent::Working(_))
    });
    live.conn.interrupt().unwrap();
    live.until_idle();
    live.say("again");
    live.until_idle();
    assert!(live.said("Echo: again"));
    live.conn.close();
}

fn told_of_a_new_conversation(session: &Session) -> bool {
    session.entries.iter().any(|entry| {
        matches!(&entry.kind, EntryKind::Notice(Notice::Info { level, .. })
            if level == "conversation_lost")
    })
}

#[test]
fn a_message_for_a_lost_conversation_starts_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = start(dir, &[("FLUX_FAKE_INIT_DELAY", "0.3")], Some("gone".into()));
    live.say("still here");
    live.until("the answer", 10, |event| {
        matches!(event, AgentEvent::TurnFinished(_))
    });
    assert!(live.said("still here"), "the message was lost");
    assert!(told_of_a_new_conversation(&live.session));
    assert!(
        live.session
            .info
            .session_id
            .as_deref()
            .is_some_and(|id| id != "gone")
    );
    live.conn.close();
}

#[test]
fn a_conversation_codex_has_saved_is_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let env = [("FLUX_FAKE_INIT_DELAY", "0.3")];
    let mut live = start_as(dir, &env, Some("gone".into()), false);
    live.say("still here");
    live.until_idle();
    assert!(!live.said("still here"), "it went to another conversation");
    assert!(!told_of_a_new_conversation(&live.session));
    live.conn.close();
}

#[test]
fn a_lost_conversation_without_a_message_is_not_replaced() {
    let mut live = start(tempfile::tempdir().unwrap(), &[], Some("gone".into()));
    live.until_idle();
    assert!(!told_of_a_new_conversation(&live.session));
    assert_ne!(live.session.status, flux_agent::Status::Draft);
    live.conn.close();
}

#[test]
fn kill_ends_a_turn_that_ignores_stop_and_the_thread_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("child.pid");
    let env = [
        ("FLUX_FAKE_CHILD_PID", &*text(&pid_file)),
        ("FLUX_FAKE_CHILD_IN_GROUP", "1"),
    ];
    let mut live = start(dir, &env, None);
    live.say("ignore-stop");
    let pid = || std::fs::read_to_string(&pid_file).ok()?.parse::<u32>().ok();
    wait_for("the command", 10, || pid().is_some());
    let child = pid().unwrap();
    live.until("turn/started", 10, |event| {
        matches!(event, AgentEvent::Working(_))
    });
    live.conn.interrupt().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(alive(child), "the turn was to ignore the interrupt");
    live.conn.kill();
    wait_for("the command to end", 5, || !alive(child));

    let thread = live.session.info.session_id.clone().unwrap();
    let mut next = start(live.dir, &[], Some(thread.clone()));
    next.say("hello");
    next.until_idle();
    assert_eq!(next.session.info.session_id, Some(thread));
    assert!(next.said("Echo: hello"));
    next.conn.close();
}
