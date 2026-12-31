use flux_dap::*;
use flux_platform::process::{self, TEST_WAIT_SCALE};
use futures::channel::mpsc::Receiver;
use serde_json::json;
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(22 * TEST_WAIT_SCALE as u64);
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Run {
    session: Option<DebugSession>,
    rx: Receiver<Vec<DebugEvent>>,
    state: DebugState,
    log: PathBuf,
    seen: Vec<DebugEvent>,
    pids: Vec<u32>,
}
fn program() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")
}
fn point(line: usize) -> Breakpoint {
    Breakpoint {
        id: BreakpointId(90 + line as u64),
        path: program(),
        line,
        enabled: true,
        details: Default::default(),
    }
}
fn start(scenario: &str) -> Run {
    Run::open(scenario, false, vec![point(1)])
}

impl Run {
    fn open(scenario: &str, tcp: bool, points: Vec<Breakpoint>) -> Self {
        Self::with_page(scenario, tcp, points, None)
    }
    fn with_page(
        scenario: &str,
        tcp: bool,
        points: Vec<Breakpoint>,
        page: Option<serde_json::Value>,
    ) -> Self {
        let log = std::env::temp_dir().join(format!(
            "dap-{}-{}-{}.txt",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            scenario
        ));
        let cwd = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut args = vec![
            cwd.join("fake/fake-adapter.py").to_string_lossy().into(),
            "--log".into(),
            log.to_string_lossy().into(),
            "--scenario".into(),
            scenario.into(),
        ];
        let transport = if tcp {
            let port = TcpListener::bind(("127.0.0.1", 0))
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            args.extend(["--port".into(), port.to_string()]);
            Transport::Tcp { port }
        } else {
            Transport::Stdio
        };
        let launch = DebugLaunch {
            adapter: "fake".into(),
            root: std::env::temp_dir(),
            program: if cfg!(windows) { "python" } else { "python3" }.into(),
            args,
            cwd,
            transport,
            start: if scenario == "attach" {
                StartKind::Attach
            } else {
                StartKind::Launch
            },
            env: vec![],
            arguments: json!({"program":program(),"exitCode":17}),
            page,
            shares_output: scenario.starts_with("shared-"),
        };
        let (session, rx) = DebugSession::start(move |_| Ok(launch), points).unwrap();
        Self {
            session: Some(session),
            rx,
            state: Default::default(),
            log,
            seen: vec![],
            pids: vec![],
        }
    }
    fn send(&self, command: DebugCommand) {
        self.session.as_ref().unwrap().send(command)
    }
    fn log(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }
    fn snapshot(&mut self) {
        let list = process::list();
        for id in self
            .log()
            .lines()
            .filter_map(|line| line.strip_prefix("pid ")?.parse::<u32>().ok())
        {
            if !self.pids.contains(&id) {
                self.pids.push(id)
            }
            for child in process::descendants(&list, id, process::started) {
                if !self.pids.contains(&child) {
                    self.pids.push(child)
                }
            }
        }
    }
    fn until(&mut self, ready: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !ready(self) {
            assert!(
                start.elapsed() < LIMIT,
                "timed out {:?}",
                self.state.status()
            );
            match self.rx.try_recv() {
                Ok(batch) => {
                    let size: usize = batch
                        .iter()
                        .map(|e| {
                            if let DebugEvent::Output(o) = e {
                                o.text.len()
                            } else {
                                0
                            }
                        })
                        .sum();
                    assert!(size <= 65536);
                    self.seen.extend(batch.clone());
                    for cmd in self.state.apply(batch) {
                        if self.session.is_some() {
                            self.send(cmd)
                        }
                    }
                }
                Err(futures::channel::mpsc::TryRecvError::Empty) => {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(_) => panic!("closed {:?}", self.state.status()),
            }
        }
        self.snapshot();
    }
    fn paused(&mut self) {
        self.until(|r| r.state.status() == &DebugStatus::Paused)
    }
    fn thread(&self) -> ThreadId {
        self.state.selected_thread().unwrap()
    }
    fn end(&mut self) {
        self.until(|r| {
            matches!(
                r.state.status(),
                DebugStatus::Ended { .. } | DebugStatus::Failed(_)
            )
        });
        assert!(!self.pids.is_empty());
        self.cleaned()
    }
    fn cleaned(&self) {
        let start = Instant::now();
        while self.pids.iter().any(|id| process::alive(*id)) {
            assert!(
                start.elapsed() < Duration::from_secs(3) * TEST_WAIT_SCALE,
                "still alive {:?}",
                self.pids
            );
            thread::sleep(Duration::from_millis(10))
        }
        let list = process::list();
        for pid in &self.pids {
            assert!(process::descendants(&list, *pid, process::started).is_empty())
        }
    }
    fn stop(&mut self) {
        self.send(DebugCommand::Stop);
        self.end();
        assert!(matches!(self.state.status(), DebugStatus::Ended { .. }))
    }
    fn eval(&self, request: u64, expression: &str) {
        self.send(DebugCommand::Evaluate {
            request,
            expression: expression.into(),
            frame: self.state.selected_frame().map(|f| f.id),
            context: EvaluateContext::Hover,
        })
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        if let Some(s) = self.session.take() {
            s.killer()()
        }
        let _ = fs::remove_file(&self.log);
        let _ = fs::remove_file(self.log.with_extension("txt.lock"));
    }
}

#[test]
fn breakpoint_step_condition_logpoint_and_exit() {
    let mut r = start("early");
    r.paused();
    assert!(r.seen.windows(3).any(|events| matches!(
        events,
        [
            DebugEvent::Threads(_),
            DebugEvent::Frames { .. },
            DebugEvent::Status(DebugStatus::Paused)
        ]
    )));
    assert_eq!(r.state.execution().unwrap().0.line, 1);
    assert_eq!(r.state.threads().len(), 2);
    assert_eq!(
        r.state.threads()[1].stop.as_ref().unwrap().reason,
        StopReason::WithOthers
    );
    assert_eq!(
        r.state.threads()[0].stop.as_ref().unwrap().breakpoints,
        [point(1).id]
    );
    assert!(r.state.frames(r.thread())[3].library);
    r.until(|r| r.state.variables().iter().any(|v| v.name == "long"));
    let value = |name: &str| {
        r.state
            .variables()
            .iter()
            .find(|row| row.name == name)
            .unwrap()
            .variable
            .as_ref()
            .unwrap()
    };
    assert!(value("long").value.len() <= 8192 && value("long").value.ends_with('…'));
    assert!(value("lazy").lazy);
    let expired = value("items").children.unwrap();
    let old = r.state.selected_frame().unwrap().id;
    r.send(DebugCommand::Step(r.thread(), Step::Over));
    r.until(|r| r.state.execution().is_some_and(|(p, _)| p.line == 2));
    assert_ne!(old, r.state.selected_frame().unwrap().id);
    r.send(DebugCommand::Variables {
        of: expired,
        page: None,
    });
    r.until(|r| {
        r.seen
            .iter()
            .any(|e| matches!(e,DebugEvent::Variables{of,variables:Err(_),..} if *of==expired))
    });
    let mut skip = point(3);
    skip.details.condition = Some("false".into());
    let mut condition = point(4);
    condition.details.condition = Some("line == 5".into());
    condition.details.hits = Some("1".into());
    let mut log = point(5);
    log.details.message = Some("at {line}".into());
    r.send(DebugCommand::Breakpoints(vec![skip, condition, log]));
    r.send(DebugCommand::Continue(r.thread()));
    r.until(|r| r.state.execution().is_some_and(|(p, _)| p.line == 4));
    r.send(DebugCommand::Continue(r.thread()));
    r.end();
    assert_eq!(r.state.status(), &DebugStatus::Ended { code: Some(17) });
    assert!(r.state.console().lines().iter().any(|l| l.text == "at 6"));
}
#[test]
fn tcp_late_initialized_and_replaced_breakpoints() {
    let mut r = Run::open("late", true, vec![point(1)]);
    r.paused();
    r.send(DebugCommand::Breakpoints(vec![point(1)]));
    r.send(DebugCommand::Breakpoints(vec![]));
    r.until(|r| r.log().contains("points 0"));
    r.stop();
    assert_eq!(r.log().matches("setBreakpoints").count(), 2);
    assert!(r.log().contains("points 0"))
}
#[test]
fn refused_launch_uses_interpolated_message() {
    let mut r = start("refuse");
    r.end();
    assert_eq!(
        r.state.status(),
        &DebugStatus::Failed(DebugError::Refused("Cannot open demo".into()))
    )
}
#[test]
fn crash_includes_stderr() {
    let mut r = start("crash");
    r.end();
    assert!(
        matches!(r.state.status(),DebugStatus::Failed(DebugError::Lost(s)) if s.contains("simulated failure"))
    )
}
/// The program prints where the adapter does: not the adapter's words before that, and all of its own,
/// after the last answer as well.
#[test]
fn what_the_adapter_prints_may_be_the_programs() {
    let said = |r: &Run, kind: OutputKind| -> String {
        let output = r.seen.iter().filter_map(|event| match event {
            DebugEvent::Output(output) if output.kind == kind => Some(output.text.as_str()),
            _ => None,
        });
        output.collect()
    };
    let mut r = Run::open("shared-output", true, vec![point(1)]);
    r.paused();
    r.until(|r| said(r, OutputKind::Stdout).contains("started\n"));
    r.until(|r| said(r, OutputKind::Stderr) == "diagnostic\n");
    r.send(DebugCommand::Continue(r.thread()));
    r.end();
    assert_eq!(r.state.status(), &DebugStatus::Ended { code: Some(17) });
    // The last character is cut: it is told only when the adapter has closed its output.
    assert_eq!(said(&r, OutputKind::Stdout), "started\nдо свидания\u{fffd}");
}
#[test]
fn the_last_words_of_a_program_are_not_the_reason_of_a_loss() {
    for (scenario, reason) in [("shared-crash", ""), ("shared-start", "no debugger here")] {
        let mut r = Run::open(scenario, true, vec![]);
        r.end();
        let lost = DebugError::Lost(reason.into());
        assert_eq!(r.state.status(), &DebugStatus::Failed(lost), "{scenario}");
    }
}
#[test]
fn initialization_times_out() {
    let mut r = start("silent-init");
    r.end();
    assert_eq!(
        r.state.status(),
        &DebugStatus::Failed(DebugError::Silent("initialize".into()))
    )
}
#[test]
fn variable_and_evaluation_timeouts_keep_session_alive() {
    let mut r = start("silent-variables");
    r.paused();
    r.eval(800, "silent");
    r.eval(801, "42");
    r.until(|r| {
        r.seen.iter().any(|e| {
            matches!(
                e,
                DebugEvent::Evaluated {
                    request: 801,
                    result: Ok(_)
                }
            )
        })
    });
    r.until(|r| {
        r.seen.iter().any(|e| {
            matches!(
                e,
                DebugEvent::Evaluated {
                    request: 800,
                    result: Err(_)
                }
            )
        })
    });
    assert!(r.state.variables().iter().any(|v| v.error.is_some()));
    assert_eq!(r.state.status(), &DebugStatus::Paused);
    r.stop()
}
#[test]
fn drop_in_launch() {
    let mut r = start("silent-launch");
    r.until(|r| {
        r.state
            .console()
            .lines()
            .iter()
            .any(|l| l.text == "launch pending")
    });
    r.session.take();
    r.end()
}
#[test]
fn stop_during_preparation() {
    let (tx, rx) = std::sync::mpsc::channel();
    let (session, mut events) = DebugSession::start(
        move |prep| {
            prep.step(StartStep::Building);
            thread::scope(|scope| {
                scope.spawn(|| prep.output("compiling"));
            });
            tx.send(()).unwrap();
            while !prep.canceled() {
                thread::sleep(Duration::from_millis(5))
            }
            assert!(prep.cancel_flag().load(Ordering::Acquire));
            Err(DebugError::Canceled)
        },
        vec![],
    )
    .unwrap();
    rx.recv_timeout(LIMIT).unwrap();
    session.send(DebugCommand::Stop);
    let start = Instant::now();
    let mut saw_output = false;
    loop {
        if let Ok(batch) = events.try_recv() {
            saw_output |= batch
                .iter()
                .any(|e| matches!(e,DebugEvent::Output(o) if o.kind==OutputKind::Build));
            if batch.contains(&DebugEvent::Status(DebugStatus::Failed(
                DebugError::Canceled,
            ))) {
                assert!(saw_output);
                break;
            }
        }
        assert!(start.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(5))
    }
}
#[test]
fn double_stop_and_graceful_timeout() {
    let mut r = start("stubborn");
    r.paused();
    r.send(DebugCommand::Stop);
    r.until(|r| r.log().contains("terminate\n"));
    r.send(DebugCommand::Stop);
    r.end();
    let mut r = start("stubborn");
    r.paused();
    r.stop();
    assert!(r.log().contains("terminateDebuggee True"))
}
#[test]
fn running_and_attached() {
    let mut r = start("idle");
    r.until(|r| !r.state.threads().is_empty());
    assert_eq!(r.state.status(), &DebugStatus::Running);
    r.stop();
    let mut r = start("attach");
    r.paused();
    r.stop();
    assert!(!r.log().contains("terminate\n"));
    assert!(r.log().contains("terminateDebuggee False"))
}
#[test]
fn detached_descendant_and_killer() {
    let mut r = start("grandchild");
    r.paused();
    assert!(r.pids.len() >= 2);
    r.stop();
    let mut r = start("grandchild");
    r.paused();
    let killer = r.session.as_ref().unwrap().killer();
    r.session.take();
    killer();
    r.end()
}
fn children(tcp: bool) {
    let mut r = Run::open("children", tcp, vec![point(1)]);
    r.until(|r| {
        r.state
            .threads()
            .iter()
            .filter(|t| t.stop.is_some())
            .count()
            == 4
    });
    for name in ["alpha", "beta"] {
        let id = r
            .state
            .threads()
            .iter()
            .find(|t| t.process.as_deref() == Some(name))
            .unwrap()
            .id;
        assert_eq!(r.state.frames(id).len(), 4)
    }
    let ids: std::collections::HashSet<_> = r.state.threads().iter().map(|t| t.id).collect();
    assert_eq!(ids.len(), 6);
    assert!(r.state.answer(point(1).id).unwrap().verified);
    r.stop();
    assert_eq!(r.log().matches("reverse startDebugging True").count(), 2);
}
#[test]
fn stdio_children() {
    children(false)
}
#[test]
fn tcp_children() {
    children(true)
}
#[test]
fn malformed_and_unknown_messages() {
    let mut r = start("noise");
    r.paused();
    r.stop();
    assert!(r.log().contains("reverse unsupported False"));
    assert_eq!(r.log().matches("reverse message").count(), 2);
}
#[test]
fn bounds_output_without_losing_status() {
    let mut r = start("flood");
    let start = Instant::now();
    while !r.log().contains("stackTrace") {
        assert!(start.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(10))
    }
    r.paused();
    assert!(
        r.seen
            .iter()
            .any(|e| matches!(e,DebugEvent::Output(o) if o.text.contains("dropped")))
    );
    r.stop()
}
#[test]
fn delayed_frames_and_invalidated() {
    let mut r = start("slow-stack");
    r.paused();
    assert!(r.state.selected_frame().is_none());
    r.eval(400, "release");
    r.until(|r| r.state.selected_frame().is_some());
    r.stop();
    let mut r = start("early");
    r.paused();
    let frame = r.state.selected_frame().unwrap().id;
    r.eval(401, "invalidate");
    r.until(|r| r.state.selected_frame().is_some_and(|f| f.id != frame));
    r.stop()
}
#[test]
fn exit_order() {
    for scenario in ["terminated", "exited", "reverse-exit"] {
        let mut r = Run::open(scenario, false, vec![]);
        r.end();
        assert_eq!(
            r.state.status(),
            &DebugStatus::Ended {
                code: (scenario != "terminated").then_some(17)
            }
        )
    }
}
#[test]
fn exception_and_relocation() {
    let mut r = start("exception");
    r.paused();
    r.until(|r| {
        r.state.threads()[0]
            .stop
            .as_ref()
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .contains("Bad input")
    });
    r.stop();
    let mut r = start("move");
    r.paused();
    assert_eq!(r.state.answer(point(1).id).unwrap().line, Some(2));
    r.stop()
}
#[test]
fn a_stop_says_that_the_breakpoint_is_set() {
    let mut r = Run::open("provisional", false, vec![point(1), point(3)]);
    r.until(|r| r.state.answer(point(3).id).is_some());
    // What the adapter calls its message is no reason for the user.
    assert_eq!(r.state.answer(point(3).id), Some(&Default::default()));
    r.paused();
    assert!(r.state.answer(point(1).id).unwrap().verified);
    assert!(!r.state.answer(point(3).id).unwrap().verified);
    r.stop()
}
#[test]
fn the_program_goes_on_when_its_breakpoints_are_set() {
    let mut r = start("slow-points");
    r.paused();
    // Up to a line: the breakpoint and the command come at once.
    r.send(DebugCommand::Breakpoints(vec![point(1), point(3)]));
    r.send(DebugCommand::Continue(r.thread()));
    r.until(|r| r.state.execution().is_some_and(|(p, _)| p.line == 3));
    // The line is forgotten where the program stands, and a step waits as well.
    r.send(DebugCommand::Breakpoints(vec![point(1)]));
    r.send(DebugCommand::Step(r.thread(), Step::Over));
    r.until(|r| r.state.execution().is_some_and(|(p, _)| p.line == 4));
    r.stop();
    let log = r.log();
    let sent: Vec<_> = (log.lines())
        .filter(|line| line.starts_with("points") || matches!(*line, "continue" | "next"))
        .collect();
    assert_eq!(
        sent,
        ["points 1", "points 2", "continue", "points 1", "next"]
    );
}
#[test]
fn rejects_unsupported_options() {
    let mut points = vec![point(0), point(1), point(2), point(3)];
    points[0].details.condition = Some("true".into());
    points[1].details.hits = Some("1".into());
    points[2].details.message = Some("log".into());
    let mut r = Run::open("limited", false, points);
    r.paused();
    assert_eq!(r.state.execution().unwrap().0.line, 3);
    for line in 0..3 {
        let a = r.state.answer(point(line).id).unwrap();
        assert!(!a.verified && a.message.is_some());
    }
    r.stop()
}

#[test]
fn late_threads_without_a_suggested_id() {
    let mut r = start("slow-threads");
    r.paused();
    assert!(r.state.threads().is_empty());
    r.eval(410, "release");
    r.until(|r| r.state.selected_frame().is_some());
    assert_eq!(
        r.state.threads()[1].stop.as_ref().unwrap().reason,
        StopReason::WithOthers
    );
    r.stop()
}

#[test]
fn continuing_only_one_thread_keeps_the_other_inspectable() {
    let mut r = start("partial");
    r.paused();
    let worker = r.state.threads()[1].id;
    let old = r.state.selected_frame().unwrap().id;
    r.send(DebugCommand::Continue(r.thread()));
    r.until(|r| r.state.selected_thread() == Some(worker) && r.state.selected_frame().is_some());
    assert_eq!(r.state.status(), &DebugStatus::Paused);
    assert!(r.state.threads()[0].stop.is_none());
    assert_ne!(r.state.selected_frame().unwrap().id, old);
    r.stop()
}

#[test]
fn no_configuration_done_and_pause_while_running() {
    let mut r = start("legacy");
    r.paused();
    assert!(!r.log().contains("configurationDone"));
    r.stop();
    let mut r = start("idle");
    r.until(|r| r.state.threads().len() == 2);
    r.send(DebugCommand::Pause(r.state.threads()[0].id));
    r.paused();
    assert_eq!(
        r.state.threads()[0].stop.as_ref().unwrap().reason,
        StopReason::Pause
    );
    r.stop()
}

#[test]
fn stop_interrupts_initialize() {
    let mut r = start("silent-init");
    r.until(|r| r.log().contains("initialize"));
    r.stop()
}

#[test]
fn full_event_queue_preserves_status_and_final_reply() {
    let (done, wait) = std::sync::mpsc::channel();
    let (_handle, mut rx) = DebugSession::start(
        move |prep| {
            for i in 0..50 {
                prep.step(StartStep::Installing {
                    text: i.to_string(),
                    fraction: None,
                });
            }
            done.send(()).unwrap();
            Err(DebugError::NothingBuilt)
        },
        vec![],
    )
    .unwrap();
    wait.recv_timeout(LIMIT).unwrap();
    let start = Instant::now();
    let mut received = vec![];
    loop {
        match rx.try_recv() {
            Ok(events) => received.extend(events),
            Err(futures::channel::mpsc::TryRecvError::Empty) => {
                thread::sleep(Duration::from_millis(5))
            }
            Err(_) => break,
        }
        assert!(start.elapsed() < LIMIT);
    }
    assert_eq!(received.len(), 51);
    assert_eq!(
        received.last(),
        Some(&DebugEvent::Status(DebugStatus::Failed(
            DebugError::NothingBuilt
        )))
    );
}
#[test]
fn one_large_event_can_fill_several_batches_without_loss() {
    let mut r = start("burst");
    r.paused();
    let text: String = r
        .seen
        .iter()
        .filter_map(|e| {
            if let DebugEvent::Output(o) = e {
                Some(o.text.as_str())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(text.matches("1234567890\n").count(), 25000);
    assert!(text.contains("LAST LINE\n"));
    assert!(!text.contains("dropped"));
    r.stop()
}

#[test]
fn dying_adapter_cannot_orphan_a_detached_grandchild() {
    let mut r = start("grandchild");
    r.paused();
    assert!(r.pids.len() >= 2);
    assert!(process::terminate(r.pids[0]));
    r.end();
    assert!(matches!(
        r.state.status(),
        DebugStatus::Failed(DebugError::Lost(_))
    ))
}

#[test]
fn rejected_child_explains_the_failure_without_ending_the_parent() {
    let mut r = start("broken-child");
    r.until(|r| {
        r.state
            .console()
            .lines()
            .iter()
            .any(|l| l.text.contains("Cannot open demo"))
    });
    assert_eq!(r.state.status(), &DebugStatus::Running);
    r.stop()
}

#[test]
fn stop_waits_for_cleanup_and_keeps_late_output() {
    let mut r = start("cleanup");
    r.paused();
    r.stop();
    assert!(
        r.state
            .console()
            .lines()
            .iter()
            .any(|l| l.text == "cleanup finished")
    );
    let mut r = start("closing");
    r.end();
    assert!(
        r.state
            .console()
            .lines()
            .iter()
            .any(|l| l.text == "final summary")
    );
    assert_eq!(r.state.status(), &DebugStatus::Ended { code: Some(5) })
}

#[test]
fn frame_less_evaluation_uses_the_sole_active_child() {
    let mut r = start("single");
    r.until(|r| !r.state.threads().is_empty());
    assert!(r.state.threads().iter().all(|t| t.process.is_none()));
    r.eval(99, "42");
    r.until(|r| {
        r.seen.iter().any(|e| {
            matches!(
                e,
                DebugEvent::Evaluated {
                    request: 99,
                    result: Ok(_)
                }
            )
        })
    });
    r.stop()
}

#[test]
fn pending_child_connect_does_not_delay_root_death() {
    let mut r = start("unreachable");
    r.until(|r| r.log().contains("connecting") && !r.state.threads().is_empty());
    let start = Instant::now();
    process::terminate(r.pids[0]);
    r.end();
    assert!(start.elapsed() < Duration::from_secs(3) * TEST_WAIT_SCALE)
}

#[test]
fn output_groups_and_invalidation_preserve_context() {
    let mut r = start("group");
    r.paused();
    let lines: Vec<_> = r
        .state
        .console()
        .lines()
        .iter()
        .take(7)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(
        lines,
        ["header", "  ab", "  c", "  inner", "    d", "  done", "end"]
    );
    r.stop();
    let mut r = start("exception");
    r.paused();
    let frame = r.state.frames(r.thread())[2].id;
    for c in r.state.select_frame(frame) {
        r.send(c)
    }
    r.eval(20, "invalidate");
    r.until(|r| r.state.selected_frame().is_some_and(|f| f.id != frame));
    assert_eq!(r.state.selected_frame().unwrap().name, "main");
    assert_eq!(
        r.state.threads()[0].stop.as_ref().unwrap().text.as_deref(),
        Some("DemoError: Bad input")
    );
    r.stop()
}

fn site(server: &str, child: &str, tcp: bool) -> Run {
    let page = json!({"name":"browser","scenario":child,"program":program(),"url":"{url}","nested":[{"url":"prefix-{url}"}]});
    Run::with_page(server, tcp, vec![point(1)], Some(page))
}
#[test]
fn page_launches_once_and_shares_breakpoints() {
    for (server, tcp, url) in [
        ("site", true, "http://localhost:5173/app"),
        ("site-split", false, "https://localhost:4173/app"),
    ] {
        let mut r = site(server, "child", tcp);
        r.paused();
        assert_eq!(r.state.execution().unwrap().0.line, 1);
        assert!(r.log().contains(&format!("url {url} prefix-{url}")));
        r.stop();
        assert_eq!(r.log().matches("url ").count(), 1);
        assert_eq!(r.log().matches("disconnect").count(), 2)
    }
}
#[test]
fn refused_or_closed_page_leaves_the_server_running() {
    for (child, text) in [
        ("refuse", "Cannot open demo"),
        ("site-close", "page closed"),
    ] {
        let mut r = site("site", child, true);
        r.until(|r| {
            r.state
                .console()
                .lines()
                .iter()
                .any(|l| l.text.contains(text))
        });
        assert_eq!(r.state.status(), &DebugStatus::Running);
        r.eval(455, "42");
        r.until(|r| {
            r.seen.iter().any(|e| {
                matches!(
                    e,
                    DebugEvent::Evaluated {
                        request: 455,
                        result: Ok(_)
                    }
                )
            })
        });
        r.stop()
    }
}
#[test]
fn panic_in_preparation_has_a_final_status() {
    let (_handle, mut rx) = DebugSession::start(|_| panic!("probe"), vec![]).unwrap();
    let start = Instant::now();
    loop {
        if let Ok(batch) = rx.try_recv() {
            assert!(matches!(
                batch.last(),
                Some(DebugEvent::Status(DebugStatus::Failed(_)))
            ));
            break;
        }
        assert!(start.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(5))
    }
}
fn python(script: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new(if cfg!(windows) { "python" } else { "python3" });
    cmd.args(["-c", script]);
    cmd
}
#[test]
fn preparation_commands_have_separate_streams_and_an_exit_status() {
    let (tx, rx) = std::sync::mpsc::channel();
    let (_session, _events) = DebugSession::start(
        move |prep| {
            let me = thread::current().id();
            let mut lines = vec![];
            let status = prep.run(
                python("import sys;print('hello');print('err',file=sys.stderr);sys.exit(4)"),
                |kind, text| {
                    assert_eq!(thread::current().id(), me);
                    lines.push((kind, text.to_owned()))
                },
            )?;
            let missing = prep.run(
                std::process::Command::new("flux-dap-missing-probe"),
                |_, _| {},
            );
            tx.send((lines, status.code(), missing)).unwrap();
            Err(DebugError::NothingBuilt)
        },
        vec![],
    )
    .unwrap();
    let (lines, status, missing) = rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(status, Some(4));
    assert!(lines.contains(&(OutputKind::Stdout, "hello".into())));
    assert!(lines.contains(&(OutputKind::Stderr, "err".into())));
    assert!(matches!(missing, Err(DebugError::MissingProgram(_))))
}
#[test]
fn preparation_stop_drop_and_killer_reap_both_processes() {
    for how in 0..3 {
        let (tx, rx) = std::sync::mpsc::channel();
        let (session,mut events)=DebugSession::start(move|prep|{
            let script="import os,sys,time,subprocess\np=subprocess.Popen([sys.executable,'-c','import time;time.sleep(30)'],start_new_session=os.name!='nt')\nprint(os.getpid(),p.pid,flush=True)\ntime.sleep(30)";
            prep.run(python(script),|_,text|{tx.send(text.to_string()).unwrap();})?;
            Err(DebugError::NothingBuilt)
        },vec![]).unwrap();
        let pids: Vec<u32> = rx
            .recv_timeout(LIMIT)
            .unwrap()
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(pids.len(), 2);
        assert!(
            process::descendants(&process::list(), pids[0], process::started).contains(&pids[1])
        );
        match how {
            0 => session.send(DebugCommand::Stop),
            1 => drop(session),
            _ => session.killer()(),
        }
        let start = Instant::now();
        loop {
            if let Ok(batch) = events.try_recv()
                && batch.contains(&DebugEvent::Status(DebugStatus::Failed(
                    DebugError::Canceled,
                )))
            {
                break;
            }
            assert!(start.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(10))
        }
        while pids.iter().any(|pid| process::alive(*pid)) {
            assert!(start.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(10))
        }
    }
}

#[test]
fn reverse_connect_overrides_stdio_without_an_extra_process() {
    let mut r = start("connect");
    r.paused();
    assert!(r.log().contains("child connected"));
    assert_eq!(r.log().matches("pid ").count(), 1);
    assert_eq!(r.state.execution().unwrap().0.line, 1);
    r.stop()
}

#[path = "session/updates.rs"]
mod updates;
