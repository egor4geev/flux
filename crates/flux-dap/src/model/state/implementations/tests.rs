use crate::*;
use std::time::{Duration, Instant};

fn output(text: &str) -> DebugEvent {
    DebugEvent::Output(DebugOutput {
        kind: OutputKind::Stdout,
        text: text.into(),
        place: None,
        children: None,
    })
}

fn stop(id: u64, name: &str) -> Vec<DebugEvent> {
    let frame = StackFrame {
        id: FrameId(id),
        name: name.into(),
        source: None,
        place: Some(Place {
            path: "file.rs".into(),
            line: id as usize,
            column: 0,
        }),
        label: false,
        library: false,
    };
    let runtime = StackFrame {
        id: FrameId(id + 1),
        name: "runtime".into(),
        place: None,
        library: true,
        ..frame.clone()
    };
    let thread = ThreadId(3);
    vec![
        DebugEvent::Threads(vec![DebugThread {
            id: thread,
            name: "main".into(),
            process: None,
            stop: Some(Stop {
                reason: StopReason::Step,
                text: None,
                breakpoints: vec![],
            }),
        }]),
        DebugEvent::Frames {
            thread,
            from: 0,
            frames: vec![runtime, frame],
            total: Some(30),
        },
        DebugEvent::Status(DebugStatus::Paused),
    ]
}
fn scopes(id: u64) -> DebugEvent {
    DebugEvent::Scopes {
        frame: FrameId(id),
        scopes: vec![
            Scope {
                name: "Locals".into(),
                kind: ScopeKind::Locals,
                variables: VariablesRef(id),
                costly: false,
            },
            Scope {
                name: "Registers".into(),
                kind: ScopeKind::Registers,
                variables: VariablesRef(id + 99),
                costly: true,
            },
        ],
    }
}
fn variable(value: usize) -> Variable {
    Variable {
        name: "v".into(),
        value: value.to_string(),
        type_name: None,
        children: None,
        indexed: None,
        expression: None,
        lazy: false,
        internal: false,
    }
}
fn variables(id: u64, value: usize) -> DebugEvent {
    DebugEvent::Variables {
        of: VariablesRef(id),
        page: None,
        variables: Ok(vec![
            variable(1),
            Variable {
                children: Some(VariablesRef(id + 1)),
                indexed: Some(2500),
                ..variable(value)
            },
        ]),
    }
}
fn page(id: u64, from: usize) -> DebugEvent {
    DebugEvent::Variables {
        of: VariablesRef(id + 1),
        page: Some((from, 100)),
        variables: Ok((from..from + 100).map(variable).collect()),
    }
}

#[test]
fn restores_expansion_and_compares_shadowed_values_across_steps() {
    let mut s = DebugState::default();
    assert_eq!(
        s.apply(stop(10, "tick")),
        [DebugCommand::Scopes(FrameId(10))]
    );
    assert!(!s.execution().unwrap().1);
    assert!(s.has_more_frames(ThreadId(3)));
    assert_eq!(
        s.apply(vec![scopes(10)]),
        [DebugCommand::Variables {
            of: VariablesRef(10),
            page: None
        }]
    );
    s.apply(vec![variables(10, 2)]);
    let path = s.variables()[2].path.clone();
    assert_ne!(s.variables()[1].path, path);
    assert_eq!(
        s.toggle(&path),
        [DebugCommand::Variables {
            of: VariablesRef(11),
            page: Some((0, 100))
        }]
    );
    s.apply(vec![page(10, 0)]);
    let more = s.variables()[103].path.clone();
    assert_eq!(
        s.toggle(&more),
        [DebugCommand::Variables {
            of: VariablesRef(11),
            page: Some((100, 100))
        }]
    );
    assert!(s.toggle(&more).is_empty());
    s.apply(vec![page(10, 100)]);
    assert_eq!(s.variables()[203].more, Some(200));
    s.apply(vec![DebugEvent::Status(DebugStatus::Running)]);
    assert!(s.variables().iter().all(|r| r.stale));
    s.apply(stop(20, "tick"));
    s.apply(vec![scopes(20)]);
    assert!(s.variables()[2].stale);
    assert_eq!(
        s.apply(vec![variables(20, 3)]),
        [DebugCommand::Variables {
            of: VariablesRef(21),
            page: Some((0, 100))
        }]
    );
    assert!(s.variables()[2].changed);
    assert!(!s.variables()[1].changed);
    assert!(s.variables()[3].stale);
    s.apply(vec![page(20, 0)]);
    assert!(!s.variables()[3].stale);
    s.apply(vec![DebugEvent::Status(DebugStatus::Running)]);
    s.apply(stop(30, "other"));
    s.apply(vec![scopes(30), variables(30, 7)]);
    assert!(s.variables().iter().all(|v| !v.changed));
}

#[test]
fn frame_cache_and_out_of_order_watch_errors() {
    let mut s = DebugState::default();
    s.add_watch("line");
    let commands = s.apply(stop(1, "main"));
    assert_eq!(commands.len(), 2);
    s.apply(vec![scopes(1), variables(1, 2)]);
    let other = s.select_frame(FrameId(2));
    assert_eq!(other.len(), 2);
    s.apply(vec![
        DebugEvent::Evaluated {
            request: 2,
            result: Err("no source".into()),
        },
        DebugEvent::Evaluated {
            request: 1,
            result: Ok(Evaluation {
                indexed: None,
                value: "3".into(),
                type_name: None,
                children: None,
            }),
        },
    ]);
    assert_eq!(s.watches()[0].result, Some(Err("no source".into())));
    assert!(s.select_frame(FrameId(1)).is_empty());
    assert_eq!(
        s.watches()[0]
            .result
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .value,
        "3"
    );
    let regs = s.variables()[3].path.clone();
    assert_eq!(
        s.toggle(&regs),
        [DebugCommand::Variables {
            of: VariablesRef(100),
            page: None
        }]
    );
    s.apply(vec![DebugEvent::Status(DebugStatus::Running)]);
    assert_eq!(s.apply(stop(6, "main")).len(), 2);
    assert!(s.watches()[0].stale);
    s.remove_watch(0);
    assert!(s.watches().is_empty())
}

#[test]
fn console_keeps_numbers_and_partial_lines() {
    let mut s = DebugState::default();
    s.apply(vec![output("hel"), output("lo\r"), output("\nnext\n")]);
    assert_eq!(s.console().lines()[0].text, "hello");
    s.apply(vec![output(&"abc\n".repeat(10000))]);
    assert!(s.console().dropped());
    assert_eq!(s.console().lines().len(), 10000);
    assert_eq!(s.console().lines()[0].number, 3);
    s.clear_console();
    s.apply(vec![output(&"🌍".repeat(1_100_000))]);
    assert!(s.console().dropped());
    assert_eq!(s.console().lines()[0].number, 10003);
    assert_eq!(s.console().lines()[0].text.len(), 4 * 1024 * 1024);
    s.evaluate("oops");
    s.apply(vec![DebugEvent::Evaluated {
        request: 1,
        result: Err("error".into()),
    }]);
    assert_eq!(s.console().lines().back().unwrap().text, "error")
}

#[test]
fn a_failed_expression_says_why_without_the_frames_of_the_runtime() {
    let mut state = DebugState::default();
    state.evaluate("y");
    let told = "Uncaught ReferenceError: y is not defined\n    at total (/p/orders.js:12:3)\n    \
                at <anonymous> (<node_internals>/internal/modules/cjs/loader:1282:12)\n    \
                at node:internal/main/run_main_module:36:49\n";
    state.apply(vec![DebugEvent::Evaluated {
        request: 1,
        result: Err(told.into()),
    }]);
    let lines: Vec<&str> = state.console().lines().iter().map(|l| &*l.text).collect();
    assert_eq!(
        lines,
        [
            "> y",
            "Uncaught ReferenceError: y is not defined",
            "    at total (/p/orders.js:12:3)"
        ]
    );
}

#[test]
fn output_batch_cost() {
    let mut s = DebugState::default();
    let mut samples = vec![];
    for _ in 0..15 {
        let batch = vec![output("a line of output\n"); 1000];
        let now = Instant::now();
        s.apply(batch);
        samples.push(now.elapsed())
    }
    samples.sort();
    println!("1000 output events, median {:?}", samples[7]);
    if !cfg!(debug_assertions) {
        assert!(samples[7] < Duration::from_millis(2))
    }
}
#[test]
fn another_stop_keeps_the_selected_frame_until_its_thread_runs() {
    let mut state = DebugState::default();
    state.apply(stop(1, "main"));
    state.select_frame(FrameId(2));
    let mut first = state.threads()[0].clone();
    let next = DebugThread {
        id: ThreadId(4),
        ..first.clone()
    };
    let mut events = stop(3, "other");
    events[0] = DebugEvent::Threads(vec![first.clone(), next.clone()]);
    if let DebugEvent::Frames { thread, .. } = &mut events[1] {
        *thread = next.id
    }
    state.apply(events);
    assert_eq!(state.selected_frame().unwrap().id, FrameId(2));
    first.stop = None;
    state.apply(vec![
        DebugEvent::Threads(vec![first, next]),
        DebugEvent::Status(DebugStatus::Paused),
    ]);
    assert_eq!(state.selected_frame().unwrap().id, FrameId(3))
}

fn evaluated(request: u64, reference: u64) -> DebugEvent {
    DebugEvent::Evaluated {
        request,
        result: Ok(Evaluation {
            indexed: None,
            value: "point".into(),
            type_name: None,
            children: Some(VariablesRef(reference)),
        }),
    }
}

#[test]
fn repl_refreshes_expanded_variables_and_watches_once_without_flicker() {
    let mut state = DebugState::default();
    state.add_watch("point");
    state.apply(stop(10, "tick"));
    state.apply(vec![scopes(10), variables(10, 2), evaluated(1, 30)]);
    let path = state.variables()[2].path.clone();
    state.toggle(&path);
    state.apply(vec![page(10, 0)]);
    let watch = state.watch_rows()[0].path.clone();
    assert_eq!(
        state.toggle(&watch),
        [DebugCommand::Variables {
            of: VariablesRef(30),
            page: None
        }]
    );
    state.apply(vec![variables(30, 4)]);
    assert_eq!(state.watch_rows().len(), 3);
    state.evaluate("point.x = 2");
    let commands = state.apply(vec![evaluated(2, 40)]);
    assert_eq!(commands.len(), 2);
    assert!(commands.contains(&DebugCommand::Scopes(FrameId(10))));
    assert!(state.variables()[3].stale);
    assert!(state.watch_rows()[1].stale);
    assert_eq!(
        state
            .apply(vec![scopes(10), variables(10, 8), evaluated(3, 50)])
            .len(),
        2
    );
    assert!(state.variables()[2].changed);
    assert!(state.watch_rows()[1].stale);
    state.apply(vec![variables(50, 5)]);
    assert!(state.watch_rows()[2].changed);
    assert!(!state.watch_rows()[2].stale);
    let number = state.console().lines().back().unwrap().number;
    let console = state.console_rows(number)[0].path.clone();
    assert_eq!(
        state.toggle(&console),
        [DebugCommand::Variables {
            of: VariablesRef(40),
            page: None
        }]
    );
    state.apply(vec![variables(40, 1)]);
    assert_eq!(state.console_rows(number).len(), 3);
    state.apply(vec![DebugEvent::Status(DebugStatus::Running)]);
    assert!(state.toggle(&console).is_empty());
    assert_eq!(state.console_rows(number).len(), 3);
    assert!(state.console_rows(number)[0].stale);
}

#[test]
fn output_object_and_watch_error_are_visible_rows() {
    let mut state = DebugState::default();
    state.add_watch("unknown");
    state.apply(stop(10, "tick"));
    state.apply(vec![
        DebugEvent::Evaluated {
            request: 1,
            result: Err("unknown name".into()),
        },
        DebugEvent::Output(DebugOutput {
            kind: OutputKind::Console,
            text: String::new(),
            place: None,
            children: Some(VariablesRef(800)),
        }),
    ]);
    assert_eq!(state.watch_rows()[0].error.as_deref(), Some("unknown name"));
    let key = state.console_rows(1)[0].path.clone();
    assert_eq!(
        state.toggle(&key),
        [DebugCommand::Variables {
            of: VariablesRef(800),
            page: None
        }]
    );
    state.apply(vec![variables(800, 3)]);
    let node = state.console_rows(1)[2].path.clone();
    assert_eq!(
        state.toggle(&node),
        [DebugCommand::Variables {
            of: VariablesRef(801),
            page: Some((0, 100))
        }]
    );
    state.clear_console();
    assert!(state.console_rows(1).is_empty());
}

#[test]
fn long_unfinished_line_has_amortized_eviction() {
    let mut state = DebugState::default();
    state.apply(vec![output(&"x".repeat(65536)); 64]);
    let batch = vec![output("x"); 1000];
    let start = Instant::now();
    state.apply(batch);
    let elapsed = start.elapsed();
    println!("1000 one-byte events on a full line {elapsed:?}");
    assert!(state.console().dropped());
    assert!(state.console().lines()[0].text.len() <= 4 * 1024 * 1024);
    if !cfg!(debug_assertions) {
        assert!(elapsed < Duration::from_millis(2))
    }
}

#[test]
fn the_console_as_plain_text_keeps_its_places() {
    let mut state = DebugState::default();
    state.apply(vec![output("\x1b[31mone\x1b[0m\r\ntwo\n"), output("thr")]);
    let printed = state.console().printed();
    assert_eq!((printed.gone, printed.text.as_str()), (0, "one\ntwo\nthr"));
    state.clear_console();
    state.apply(vec![output("ee\n")]);
    let printed = state.console().printed();
    assert_eq!((printed.gone, printed.text.as_str()), (11, "ee\n"));
    // Whatever goes from the beginning, what stays is where it was.
    let mut whole = String::from("one\ntwo\nthree\n");
    for number in 0..10_050 {
        let line = format!("\x1b[1m{number}\x1b[0m\n");
        whole.push_str(&format!("{number}\n"));
        state.apply(vec![output(&line)]);
    }
    let printed = state.console().printed();
    assert!(printed.gone > 11);
    assert_eq!(whole[printed.gone..], printed.text);
}

#[test]
fn an_expression_is_evaluated_in_its_frame_and_seen_in_the_console() {
    let mut state = DebugState::default();
    state.apply(stop(7, "here"));
    let (request, command) = state.evaluate_in(FrameId(8), "a + 1");
    let DebugCommand::Evaluate { frame, context, .. } = command else {
        panic!("{command:?}");
    };
    // The words of a console entry may be a command of the debugger itself.
    assert_eq!((frame, context), (Some(FrameId(8)), EvaluateContext::Watch));
    let result = Err("no such name".into());
    state.apply(vec![DebugEvent::Evaluated { request, result }]);
    let lines: Vec<_> = state
        .console()
        .lines()
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(lines, ["> a + 1", "no such name"]);
    assert_eq!(
        state.selected_frame().map(|frame| frame.id),
        Some(FrameId(7))
    );
}
