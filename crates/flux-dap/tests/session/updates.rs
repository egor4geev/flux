use super::*;

#[test]
fn stepping_keeps_selection_across_a_partial_resume() {
    let mut r = start("step-wait");
    r.paused();
    let selected = r.thread();
    r.send(DebugCommand::Step(selected, Step::Over));
    r.until(|r| r.state.threads()[0].stop.is_none());
    assert!(r.state.threads()[1].stop.is_some());
    assert_eq!(r.thread(), selected);
    assert!(r.state.selected_frame().is_none());
    r.eval(987, "release-step");
    r.until(|r| r.state.threads()[0].stop.is_some());
    assert_eq!(r.thread(), selected);
    assert_eq!(
        r.state.threads()[0].stop.as_ref().unwrap().reason,
        StopReason::Step
    );
    assert_eq!(r.state.execution().unwrap().0.line, 2);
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
fn an_adapter_that_is_silent_about_breakpoints_does_not_keep_the_program() {
    let mut r = start("silent-points");
    r.paused();
    r.send(DebugCommand::Breakpoints(vec![point(1), point(3)]));
    let since = Instant::now();
    r.send(DebugCommand::Step(r.thread(), Step::Over));
    r.until(|r| r.log().lines().any(|line| line == "next"));
    let took = since.elapsed();
    assert!(took >= Duration::from_secs(2), "{took:?}");
    assert!(took < Duration::from_secs(8), "{took:?}");
    r.until(|r| {
        let mut lines = r.state.console().lines().iter();
        lines.any(|line| line.text.contains("hasn't confirmed the breakpoints"))
    });
    r.stop();
}

#[test]
fn a_pause_takes_back_what_has_not_begun() {
    let mut r = start("silent-points");
    r.paused();
    r.send(DebugCommand::Breakpoints(vec![point(1), point(3)]));
    r.send(DebugCommand::Continue(r.thread()));
    r.send(DebugCommand::Pause(r.thread()));
    thread::sleep(Duration::from_millis(2500));
    let log = r.log();
    assert!(log.lines().any(|line| line == "pause"), "{log}");
    assert!(!log.lines().any(|line| line == "continue"), "{log}");
    r.stop();
}

#[test]
fn values_are_read_past_the_events() {
    let mut r = start("normal");
    r.paused();
    let frame = r.state.selected_frame().unwrap().id;
    r.until(|r| !r.state.variables().is_empty());
    let rows = r.state.variables().to_vec();
    let session = r.session.as_ref().unwrap();
    let read = |command| futures::executor::block_on(session.inspect(command));
    let Ok(DebugEvent::Scopes { scopes, .. }) = read(DebugCommand::Scopes(frame)) else {
        panic!("no scopes");
    };
    let of = scopes[0].variables;
    let Ok(DebugEvent::Variables { variables, .. }) =
        read(DebugCommand::Variables { of, page: None })
    else {
        panic!("no variables");
    };
    assert!(!variables.unwrap().is_empty());
    // What isn't there any more has no answer.
    let gone = VariablesRef(u64::MAX);
    assert!(
        read(DebugCommand::Variables {
            of: gone,
            page: None
        })
        .is_err()
    );
    assert_eq!(r.state.variables(), rows);
    r.stop();
}

#[test]
fn a_stop_of_another_thread_interrupts_a_step() {
    for reason in [
        "breakpoint",
        "exception",
        "pause",
        "entry",
        "debugger statement",
    ] {
        let mut r = start(&format!("interrupt-{reason}"));
        r.paused();
        assert!(r.state.threads()[1].stop.is_some());
        r.send(DebugCommand::Step(r.thread(), Step::Into));
        r.until(|r| {
            r.state.threads()[2]
                .stop
                .as_ref()
                .is_some_and(|s| s.reason != StopReason::WithOthers)
        });
        assert_eq!(r.thread(), r.state.threads()[2].id, "{reason}");
        assert!(r.state.selected_frame().is_some());
        r.until(|r| r.state.status() == &DebugStatus::Paused);
        r.stop()
    }
}

#[test]
fn resumed_inspection_errors_are_not_reported() {
    let mut r = start("expired");
    r.paused();
    r.send(DebugCommand::Frames {
        thread: r.thread(),
        from: 4,
    });
    r.until(|r| {
        let log = r.log();
        log.split_once("scopes\n")
            .is_some_and(|(_, tail)| tail.contains("threads\n") && tail.contains("stackTrace\n"))
    });
    r.send(DebugCommand::Continue(r.thread()));
    r.until(|r| {
        r.state
            .console()
            .lines()
            .iter()
            .any(|l| l.text == "sent refusals")
    });
    assert!(
        !r.seen
            .iter()
            .any(|e| matches!(e,DebugEvent::Output(o) if o.kind==OutputKind::Important))
    );
    r.stop()
}

#[test]
fn browser_reads_program_output_and_uses_the_first_clean_url() {
    for (scenario, url) in [
        ("webpack", "http://localhost:8080/"),
        ("dot", "http://127.0.0.1:3000"),
        ("paren", "http://127.0.0.1:3000"),
        ("args", "http://localhost:2000/"),
    ] {
        let mut r = site(scenario, "child", false);
        r.until(|r| {
            r.state
                .threads()
                .iter()
                .any(|t| t.process.as_deref() == Some(url) && t.stop.is_some())
        });
        assert!(r.log().contains(&format!("url {url} prefix-{url}")));
        r.eval(72, "rename");
        r.until(|r| {
            r.state
                .threads()
                .iter()
                .any(|t| t.process.as_deref() == Some("renamed"))
        });
        r.stop();
        assert_eq!(r.log().matches("url ").count(), 1)
    }
}

#[test]
fn failed_page_launch_does_not_stop_the_server() {
    let mut r = site("site", "no-browser", false);
    r.until(|r| {
        r.state.console().lines().iter().any(|l| {
            l.text == "The page could not be opened in the browser. Is Chrome or Edge installed?"
        })
    });
    assert!(
        !r.state
            .console()
            .lines()
            .iter()
            .any(|l| l.text.contains("Child debugger disconnected"))
    );
    assert_eq!(r.state.status(), &DebugStatus::Running);
    r.eval(90, "42");
    r.until(|r| {
        r.seen.iter().any(|e| {
            matches!(
                e,
                DebugEvent::Evaluated {
                    request: 90,
                    result: Ok(_)
                }
            )
        })
    });
    r.stop()
}

#[cfg(unix)]
#[test]
fn symlink_and_original_share_a_single_breakpoint_request() {
    let alias = std::env::temp_dir().join(format!("flux-dap-file-{}", std::process::id()));
    std::os::unix::fs::symlink(program(), &alias).unwrap();
    let mut r = Run::open(
        "early",
        false,
        vec![
            point(1),
            Breakpoint {
                path: alias.clone(),
                ..point(2)
            },
        ],
    );
    r.paused();
    fs::remove_file(alias).unwrap();
    assert_eq!(r.state.execution().unwrap().0.line, 1);
    r.send(DebugCommand::Continue(r.thread()));
    r.until(|r| r.state.execution().is_some_and(|(p, _)| p.line == 2));
    r.stop();
    assert_eq!(r.log().matches("setBreakpoints\n").count(), 1);
}

#[test]
fn watches_and_console_page_through_large_evaluations() {
    for watch in [true, false] {
        let mut r = start("early");
        r.paused();
        let commands = if watch {
            r.state.add_watch("items")
        } else {
            r.state.evaluate("items")
        };
        for cmd in commands {
            r.send(cmd)
        }
        r.until(|r| {
            r.seen.iter().any(
                |e| matches!(e,DebugEvent::Evaluated{result:Ok(v),..} if v.indexed == Some(2500)),
            )
        });
        let number = r.state.console().lines().back().unwrap().number;
        for offset in [0, 100] {
            let rows = if watch {
                r.state.watch_rows()
            } else {
                r.state.console_rows(number)
            };
            let path = rows.last().unwrap().path.clone();
            let commands = r.state.toggle(&path);
            assert!(
                matches!(commands.as_slice(), [DebugCommand::Variables{page:Some((start,100)),..}] if *start == offset)
            );
            for cmd in commands {
                r.send(cmd)
            }
            r.until(|r| {
                let rows = if watch {
                    r.state.watch_rows()
                } else {
                    r.state.console_rows(number)
                };
                rows.last().unwrap().more == Some(offset + 100)
            });
        }
        r.stop()
    }
}

#[test]
fn completed_preparation_leaves_its_daemon_running_and_identifies_a_missing_directory() {
    let (tx, rx) = std::sync::mpsc::channel();
    let (_handle,_events)=DebugSession::start(move |prep| {
        let dir = std::env::temp_dir().join("flux-missing-working-directory");
        let mut cmd = python("pass");
        cmd.current_dir(&dir);
        let missing = prep.run(cmd, |_,_| {});
        let mut id = None;
        let script = "import subprocess,sys\np=subprocess.Popen([sys.executable,'-c','import time;time.sleep(10)'],stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)\nprint(p.pid)";
        prep.run(python(script), |_,line| id=line.parse::<u32>().ok())?;
        tx.send((id,dir,missing)).unwrap();
        Err(DebugError::NothingBuilt)
    },vec![]).unwrap();
    let (id, dir, missing) = rx.recv_timeout(LIMIT).unwrap();
    let id = id.unwrap();
    thread::sleep(Duration::from_millis(100));
    assert!(process::alive(id));
    process::terminate(id);
    let at = Instant::now();
    while process::alive(id) {
        assert!(at.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(10))
    }
    assert!(matches!(missing,Err(DebugError::Spawn(s)) if s.contains(&*dir.to_string_lossy())));
}

#[test]
fn a_silent_parent_does_not_delay_the_end() {
    let mut r = start("stuck-parent");
    r.until(|r| {
        let stopped = r.state.threads().iter().filter(|t| t.stop.is_some());
        stopped.count() == 4
    });
    let at = Instant::now();
    r.stop();
    assert!(at.elapsed() < Duration::from_millis(1900));
    assert_eq!(r.log().matches("disconnect\n").count(), 3);
}

#[test]
fn an_adapter_silent_after_the_program_does_not_delay_the_end() {
    let mut r = Run::open("stuck-end", false, vec![]);
    r.until(|r| r.log().contains("disconnect\n"));
    let at = Instant::now();
    r.until(|r| matches!(r.state.status(), DebugStatus::Ended { code: Some(17) }));
    assert!(at.elapsed() < Duration::from_millis(1900));
}

#[test]
fn programs_that_have_ended_are_not_waited_for() {
    let mut r = Run::open("silent-family", false, vec![]);
    r.until(|r| r.log().contains("child ended\n"));
    let at = Instant::now();
    r.until(|r| matches!(r.state.status(), DebugStatus::Ended { .. }));
    assert!(at.elapsed() < Duration::from_millis(1900));
    let mut lines = r.state.console().lines().iter();
    assert!(lines.any(|line| line.text == "last words"));
}

#[test]
fn a_stop_right_after_the_start_is_quick() {
    let mut r = Run::open("silent-start", false, vec![]);
    r.until(|r| r.log().contains("started without a word\n"));
    let at = Instant::now();
    r.stop();
    assert!(at.elapsed() < Duration::from_millis(1900));
}

#[test]
fn an_adapter_may_take_long_to_listen() {
    let mut r = Run::open("slow-port", true, vec![point(1)]);
    r.paused();
    r.stop();
}

#[test]
fn an_adapter_that_does_not_listen_yet_is_stopped_at_once() {
    let mut r = Run::open("slow-port", true, vec![]);
    r.until(|r| r.log().contains("pid "));
    let at = Instant::now();
    r.send(DebugCommand::Stop);
    r.end();
    assert!(at.elapsed() < Duration::from_millis(1900));
    let canceled = DebugStatus::Failed(DebugError::Canceled);
    assert_eq!(r.state.status(), &canceled);
}

#[test]
fn a_stack_dropped_by_a_step_is_not_an_error_for_the_person() {
    let mut r = start("canceled-stack");
    r.paused();
    r.send(DebugCommand::Frames {
        thread: r.thread(),
        from: 4,
    });
    r.until(|r| r.log().contains("stack held\n"));
    let place = |r: &Run| r.state.execution().map(|(place, _)| place.clone());
    let before = place(&r);
    r.send(DebugCommand::Step(r.thread(), Step::Over));
    r.until(|r| r.state.status() == &DebugStatus::Paused && place(r) != before);
    assert!(
        !r.seen
            .iter()
            .any(|e| matches!(e, DebugEvent::Output(o) if o.kind == OutputKind::Important))
    );
    r.stop()
}

#[test]
fn a_refused_list_of_threads_is_not_an_error_for_the_person() {
    let mut r = start("refused-threads");
    r.paused();
    assert!(r.log().contains("threads\n"));
    assert!(
        !r.seen
            .iter()
            .any(|e| matches!(e, DebugEvent::Output(o) if o.kind == OutputKind::Important))
    );
    r.stop()
}
