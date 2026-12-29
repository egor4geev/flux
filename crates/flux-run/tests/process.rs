#![cfg(unix)]
use flux_run::*;
use futures::channel::mpsc::TryRecvError;
use std::time::{Duration, Instant};

fn spec(script: &str) -> RunSpec {
    RunSpec {
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        cwd: std::env::temp_dir(),
        env: vec![("FLUX_RUN_TEST".into(), "demo".into())],
        pre_launch: None,
    }
}

fn events(spec: RunSpec, stop: bool) -> Vec<RunEvent> {
    let mut handle = RunHandle::spawn(spec).unwrap();
    let mut rx = handle.take_events().unwrap();
    assert!(handle.take_events().is_none());
    let mut out = vec![];
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        if Instant::now() > deadline {
            handle.stop();
            panic!("run timed out")
        }
        match rx.try_recv() {
            Ok(event) => {
                if stop && event == RunEvent::OutputLine("ready".into()) {
                    assert!(handle.is_running());
                    handle.stop();
                    handle.stop();
                }
                out.push(event)
            }
            Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
            Err(TryRecvError::Closed) => break,
        }
    }
    assert!(!handle.is_running());
    assert!(matches!(out.last(), Some(RunEvent::Exited(_))));
    out
}

#[test]
fn output() {
    let mut s = spec(r#"printf '\377\nafter\n'; printf "$FLUX_RUN_TEST" >&2"#);
    s.pre_launch = Some(("/bin/echo".into(), vec!["build".into()]));
    let log = events(s, false);
    assert_eq!(log[0], RunEvent::StateChanged(RunState::Building));
    let index = log
        .iter()
        .position(|v| *v == RunEvent::StateChanged(RunState::Running))
        .unwrap();
    assert!(log[..index].contains(&RunEvent::OutputLine("build".into())));
    for line in ["�", "after", "demo"] {
        assert!(log[index..].contains(&RunEvent::OutputLine(line.into())))
    }
    assert_eq!(
        log[log.len() - 2..],
        [
            RunEvent::StateChanged(RunState::Exited { code: Some(0) }),
            RunEvent::Exited(Some(0))
        ]
    );
}

#[test]
fn failed_build() {
    let mut s = spec("echo unexpected");
    s.pre_launch = Some(("/bin/sh".into(), vec!["-c".into(), "exit 42".into()]));
    let log = events(s, false);
    assert!(!log.contains(&RunEvent::StateChanged(RunState::Running)));
    assert!(matches!(
        log[log.len() - 2],
        RunEvent::StateChanged(RunState::Failed { .. })
    ));
    assert_eq!(log.last(), Some(&RunEvent::Exited(Some(42))));
}

#[test]
fn cancel_and_restart() {
    let long = spec("sleep 30 & echo ready; wait");
    let mut build = spec("echo unexpected");
    build.pre_launch = Some((long.program.clone(), long.args.clone()));
    let log = events(build, true);
    assert!(!log.contains(&RunEvent::StateChanged(RunState::Running)));
    assert_eq!(events(long, true).last(), Some(&RunEvent::Exited(None)));
    assert_eq!(
        events(spec("exit 7"), false).last(),
        Some(&RunEvent::Exited(Some(7)))
    );
}

#[test]
fn literal_arguments() {
    let arg = r#"$(printf INJECTED) ; echo "not executed" && $HOME `pwd`"#;
    let mut s = spec("");
    s.program = "/bin/echo".into();
    s.args = vec![arg.into()];
    assert!(events(s, false).contains(&RunEvent::OutputLine(arg.into())));
}

#[test]
fn inherited_pipe() {
    let log = events(spec("sleep 3 & exit 0"), false);
    assert_eq!(log.last(), Some(&RunEvent::Exited(Some(0))));
}

#[test]
fn spawn_error() {
    let mut s = spec("");
    s.cwd.push("flux-run-missing-working-dir");
    let log = events(s, false);
    assert!(matches!(
        log[log.len() - 2],
        RunEvent::StateChanged(RunState::Failed { .. })
    ));
}
