//! A session told of what its program does, without a window and an adapter.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_dap::{
    AdapterRegistry, DebugError, DebugEvent, DebugRequest, DebugStatus, DebugThread, FrameId,
    Place, Scope, ScopeKind, StackFrame, StartStep, Stop, StopReason, ThreadId, Variable,
    VariablesRef,
};
use flux_run::{RunConfig, TestId};
use gpui::EntityId;

use crate::base::telemetry::{DebugAdapterKind, EventValue};
use crate::debug::model::debugger::{Pace, Session};
use crate::debug::model::for_agents::StopReport;
use crate::run::api::StartedBy;

const MAIN: ThreadId = ThreadId(1);

fn session() -> Session {
    Session::new(
        1,
        DebugRequest {
            root: PathBuf::from("/shop"),
            config: config("orders"),
            tests: Vec::new(),
        },
        StartedBy::Person,
    )
}

fn config(name: &str) -> RunConfig {
    RunConfig::new_project(format!("project-{name}"), name)
}

/// The main thread stands at the line, or runs.
fn threads(stop: Option<StopReason>) -> DebugEvent {
    DebugEvent::Threads(vec![DebugThread {
        id: MAIN,
        name: "main".into(),
        process: None,
        stop: stop.map(|reason| Stop {
            reason,
            text: Some("no stock".into()),
            breakpoints: Vec::new(),
        }),
    }])
}

fn stands(frame: u64, reason: StopReason) -> Vec<DebugEvent> {
    let call = |id: u64, line| StackFrame {
        id: FrameId(id),
        name: "total".into(),
        place: Some(Place {
            path: "/shop/orders.js".into(),
            line,
            column: 0,
        }),
        source: None,
        library: false,
        label: false,
    };
    vec![
        threads(Some(reason)),
        DebugEvent::Frames {
            thread: MAIN,
            from: 0,
            frames: vec![call(frame, 13), call(frame + 1, 20)],
            total: Some(2),
        },
        DebugEvent::Status(DebugStatus::Paused),
    ]
}

/// As the debugger of the window does with a batch.
fn tell(session: &mut Session, events: Vec<DebugEvent>) -> bool {
    session.apply(events);
    let running = matches!(session.status(), DebugStatus::Running | DebugStatus::Paused);
    if running && session.launched.is_none() {
        session.launched = Some(Instant::now());
    }
    session.settle();
    session.pace = session.pace_without_held();
    session.new_frame()
}

fn status(status: DebugStatus) -> Vec<DebugEvent> {
    vec![DebugEvent::Status(status)]
}

#[test]
fn a_session_goes_from_the_start_to_the_end() {
    let mut it = session();
    assert_eq!(it.words(), "Starting the debugger…");
    tell(&mut it, status(DebugStatus::Starting(StartStep::Building)));
    assert_eq!(it.words(), "Building…");
    assert!(!it.looks_standing() && !it.is_over());

    tell(&mut it, status(DebugStatus::Running));
    assert_eq!((it.words(), it.pace()), ("Executing".into(), Pace::Gone));
    assert_eq!(it.execution(), None);

    assert!(tell(&mut it, stands(5, StopReason::Breakpoint)));
    assert!(it.stands() && it.looks_standing());
    let (place, top) = it.execution().unwrap();
    assert_eq!((place.line, top), (13, true));
    assert_eq!(it.exception(), None);

    tell(&mut it, status(DebugStatus::Ended { code: Some(3) }));
    assert!(it.is_over() && !it.looks_standing());
    assert_eq!(it.words(), "Finished · code 3");
}

/// What an agent is told; nothing — it waits on.
fn told(session: &Session, previous: Option<FrameId>, late: bool) -> Option<String> {
    StopReport::of(session, previous, late).map(|report| report.text)
}

#[test]
fn an_agent_hears_of_a_stop_once_whenever_it_comes() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    let previous = it.stands_at();
    assert_eq!(told(&it, previous, false), None);
    // It has come before the agent began to wait.
    tell(&mut it, stands(7, StopReason::Step));
    let text = told(&it, previous, false).unwrap();
    assert!(
        text.contains("reason: step\n") && text.contains("\nat: frame_id: 7 "),
        "{text}"
    );
    let previous = it.stands_at();
    tell(&mut it, status(DebugStatus::Running));
    assert_eq!(told(&it, previous, false), None);
    assert!(
        told(&it, previous, true)
            .unwrap()
            .contains("state: running. ")
    );
    tell(&mut it, stands(9, StopReason::Exception));
    let text = told(&it, previous, false).unwrap();
    assert!(text.contains("reason: exception\nexception: "), "{text}");
    assert!(it.call_to_read(Some(7)).is_err());
    // The user looks at another call: the agent's is still the innermost one.
    let _ = it.state.select_frame(FrameId(10));
    assert_eq!(it.call_to_read(None), Ok(FrameId(9)));
    assert_eq!(it.state.selected_frame().unwrap().id, FrameId(10));
}

#[test]
fn a_debugger_that_does_not_move_the_program_is_told_of() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    let previous = it.stands_at();
    it.told_to_go = Some(Instant::now());
    assert_eq!(told(&it, previous, false), None);
    assert_eq!(it.stands_at(), None);
    it.told_to_go = Instant::now().checked_sub(Duration::from_secs(6));
    let text = told(&it, previous, false).unwrap();
    assert!(text.contains("didn't move the program"), "{text}");
    it.told_to_go = None;
    assert!(
        told(&it, previous, true)
            .unwrap()
            .contains("didn't move the program")
    );
}

#[test]
fn what_an_agent_has_left_is_the_users() {
    let agent = EntityId::from(7);
    let mut it = session();
    it.by = StartedBy::Agent(agent);
    tell(&mut it, stands(5, StopReason::Breakpoint));
    assert!(it.set_taken(true) && it.is_taken());
    assert!(!it.is_left_by(EntityId::from(8)));
    assert!(it.is_left_by(agent));
    assert_eq!((it.agent(), it.is_taken()), (None, false));
}

#[test]
fn another_call_in_front_does_not_move_the_program() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    let _ = it.state.select_frame(FrameId(6));
    assert_eq!(
        it.execution().map(|(place, top)| (place.line, top)),
        Some((20, false))
    );
    assert_eq!(it.stands_in().map(|place| place.line), Some(13));
    it.hold();
    it.pace = Pace::Held;
    assert_eq!(it.stands_in().map(|place| place.line), Some(13));
    it.pace = Pace::Pale;
    assert_eq!(it.stands_in(), None);
}

#[test]
fn a_stop_is_new_once() {
    let mut it = session();
    assert!(tell(&mut it, stands(5, StopReason::Breakpoint)));
    // The same threads once more, with nothing new about the one in front.
    assert!(!tell(&mut it, vec![threads(Some(StopReason::Breakpoint))]));
    // The debugger names the calls anew at every stop, the same line or not.
    assert!(tell(&mut it, stands(7, StopReason::Step)));
}

#[test]
fn only_a_step_just_made_is_followed() {
    let mut it = session();
    assert!(!it.is_followed());
    it.stepped = Some(Instant::now());
    assert!(it.is_followed());
    assert!(!it.is_followed(), "one step, one stop");
    // It went over something long: the user may be typing elsewhere by now.
    it.stepped = Instant::now().checked_sub(Duration::from_secs(3));
    assert!(!it.is_followed());
}

#[test]
fn an_exception_tells_its_text_while_the_program_stands() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Exception));
    assert_eq!(it.exception().as_deref(), Some("no stock"));
    let mut events = vec![threads(None)];
    events.extend(status(DebugStatus::Running));
    tell(&mut it, events);
    assert_eq!(it.exception(), None);
}

#[test]
fn what_was_shown_stays_through_a_step() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    it.hold();
    it.apply(vec![
        threads(None),
        DebugEvent::Status(DebugStatus::Running),
    ]);
    assert!(it.settle(), "nothing newer has come");
    it.pace = Pace::Held;
    assert!(it.looks_standing());
    assert_eq!(it.execution().map(|(place, _)| place.line), Some(13));
    // Later than a step takes, the line in the code goes; the list is only pale.
    it.pace = Pace::Pale;
    assert_eq!(it.execution(), None);
    assert!(!it.looks_standing());
    it.apply(stands(9, StopReason::Step));
    assert!(!it.settle(), "the new stop is shown");
}

#[test]
fn a_failure_ends_it_at_any_step() {
    let steps = [
        DebugStatus::Starting(StartStep::Connecting),
        DebugStatus::Starting(StartStep::Building),
        DebugStatus::Running,
    ];
    for step in steps {
        let mut it = session();
        tell(&mut it, status(step));
        let error = DebugError::Lost("gone".into());
        tell(&mut it, status(DebugStatus::Failed(error)));
        assert!(it.is_over());
        assert_eq!((it.words(), it.pace()), ("Error".into(), Pace::Settled));
    }
}

#[test]
fn only_a_session_that_ran_is_counted_and_once() {
    let mut it = session();
    let error = DebugError::NoAdapter;
    tell(&mut it, status(DebugStatus::Failed(error)));
    assert_eq!(it.take_count(), None);

    let mut it = session();
    tell(&mut it, status(DebugStatus::Running));
    assert_eq!(
        it.take_count(),
        Some((DebugAdapterKind::Custom, EventValue::RunLt1s))
    );
    assert_eq!(it.take_count(), None);
}

#[test]
fn the_same_again_needs_no_question() {
    let mut it = session();
    assert!(it.is_of(&config("orders"), &[]));
    assert!(!it.is_of(&config("server"), &[]));
    let one = TestId {
        scope: "orders.test.js".into(),
        path: vec!["counts".into()],
    };
    assert!(!it.is_of(&config("orders"), std::slice::from_ref(&one)));
    it.request.tests = vec![one.clone()];
    assert!(it.is_of(&config("orders"), &[one]));
    assert_eq!(it.title(), "counts");
}

/// The groups of the call: `(name, reference)`, the registers among them.
fn scopes(frame: u64, groups: &[(&str, u64)]) -> DebugEvent {
    let scope = |(name, reference): &(&str, u64)| Scope {
        name: name.to_string(),
        kind: match *name {
            "Local" => ScopeKind::Locals,
            "Registers" => ScopeKind::Registers,
            _ => ScopeKind::Other,
        },
        variables: VariablesRef(*reference),
        costly: *name == "Registers",
    };
    DebugEvent::Scopes {
        frame: FrameId(frame),
        scopes: groups.iter().map(scope).collect(),
    }
}

fn holds(of: u64, names: &[&str]) -> DebugEvent {
    let variable = |name: &&str| Variable {
        name: name.to_string(),
        value: "14".into(),
        type_name: None,
        children: None,
        indexed: None,
        expression: None,
        lazy: false,
        internal: false,
    };
    DebugEvent::Variables {
        of: VariablesRef(of),
        page: None,
        variables: Ok(names.iter().map(variable).collect()),
    }
}

fn names(session: &Session) -> Vec<&str> {
    session.variables().map(|row| row.name.as_str()).collect()
}

const GROUPS: [&str; 4] = ["Local", "Static", "Global", "Registers"];

fn groups(from: u64) -> [(&'static str, u64); 4] {
    let mut number = from;
    GROUPS.map(|name| {
        number += 1;
        (name, number - 1)
    })
}

#[test]
fn a_group_without_variables_is_not_shown() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    tell(&mut it, vec![scopes(5, &groups(10))]);
    assert_eq!(names(&it), GROUPS, "nothing is known of them yet");
    tell(&mut it, vec![holds(10, &["sum"]), holds(11, &[])]);
    assert_eq!(names(&it), ["Local", "sum", "Global", "Registers"]);
    tell(&mut it, vec![holds(12, &[])]);
    // The registers nobody has opened may have something.
    assert_eq!(names(&it), ["Local", "sum", "Registers"]);
    assert!(!it.lacks_variables());

    // Through a step and until the next answers they don't come back for a moment.
    it.hold();
    tell(&mut it, status(DebugStatus::Running));
    assert_eq!(names(&it), ["Local", "sum", "Registers"]);
    tell(&mut it, stands(7, StopReason::Step));
    tell(&mut it, vec![scopes(7, &groups(20))]);
    assert!(!names(&it).contains(&"Static") && !names(&it).contains(&"Global"));
    // One that has got something comes.
    tell(&mut it, vec![holds(20, &["sum"]), holds(21, &["COUNT"])]);
    tell(&mut it, vec![holds(22, &[])]);
    assert_eq!(names(&it), ["Local", "sum", "Static", "COUNT", "Registers"]);
}

#[test]
fn a_command_of_the_debugger_is_told_from_an_expression() {
    let with = |id: &str| {
        let mut it = session();
        it.adapter = AdapterRegistry::default().get(id).cloned();
        assert!(it.adapter.is_some(), "{id}");
        it
    };
    let mut projects = with("debugpy");
    if let Some(adapter) = &mut projects.adapter {
        adapter.command = "/opt/go/bin/dlv".into();
    }
    let delve = [with("delve"), projects];
    for it in &delve {
        assert!(it.takes_for_command("dlv help"));
        assert!(it.takes_for_command(" \tdlv  config -list"));
        for expression in ["dlv", "dlvs + 1", "total(dlv )", "j.id + 1"] {
            assert!(!it.takes_for_command(expression), "{expression}");
        }
    }
    assert!(!with("debugpy").takes_for_command("dlv + 1"));
    assert!(!session().takes_for_command("dlv help"));
}

#[test]
fn a_group_that_could_not_be_read_tells_so() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    let failed = DebugEvent::Variables {
        of: VariablesRef(11),
        page: None,
        variables: Err("no memory".into()),
    };
    tell(
        &mut it,
        vec![scopes(5, &[("Local", 10), ("Static", 11)]), failed],
    );
    assert_eq!(names(&it), ["Local", "Static"]);
}

#[test]
fn a_call_without_any_variables_says_so() {
    let mut it = session();
    tell(&mut it, stands(5, StopReason::Breakpoint));
    assert!(!it.lacks_variables(), "nobody has answered yet");
    tell(&mut it, vec![scopes(5, &[("Local", 10), ("Static", 11)])]);
    assert!(!it.lacks_variables());
    tell(&mut it, vec![holds(10, &[]), holds(11, &[])]);
    assert!(names(&it).is_empty() && it.lacks_variables());

    // Another call with the same names has variables; back at the first there are none again.
    it.state.select_frame(FrameId(6));
    tell(&mut it, vec![scopes(6, &[("Local", 12), ("Static", 13)])]);
    tell(&mut it, vec![holds(12, &["id"]), holds(13, &["COUNT"])]);
    assert_eq!(names(&it), ["Local", "id", "Static", "COUNT"]);
    it.state.select_frame(FrameId(5));
    assert!(names(&it).is_empty() && it.lacks_variables());
}
