//! Runs of tests from a configuration to the results: a real process, its events, Stop.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use flux_run::{RunConfig, RunState, TestId, TestProcess, TestRun, TestStatus, test_launch};
use futures::StreamExt;
use futures::executor::block_on;

/// A `cargo` that does `script`.
fn cargo(dir: &Path, script: &str) -> RunConfig {
    let program = dir.join("cargo");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = RunConfig::new_project("proj-1", "Tests");
    config.command = program.to_string_lossy().into_owned();
    config.args = vec!["test".into()];
    config
}

/// Runs the tests to the end; `seen` hears of the run after every batch of events.
fn run(config: &RunConfig, root: &Path, mut seen: impl FnMut(&TestRun, &TestProcess)) -> TestRun {
    let launch = test_launch(config, root).unwrap().expect("a runner");
    let mut run = TestRun::new(&launch);
    let (process, mut events) = TestProcess::spawn(launch).unwrap();
    block_on(async {
        while let Some(batch) = events.next().await {
            for event in batch {
                run.apply(event);
            }
            seen(&run, &process);
        }
    });
    run
}

#[test]
fn results_come_from_a_real_process() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = cargo(
        dir.path(),
        "echo '     Running unittests src/lib.rs (target/debug/deps/orbit-1)' >&2\n\
         echo 'running 2 tests'\n\
         echo 'test parser::reads ... ok'\n\
         echo 'test parser::trims ... FAILED'\n\
         printf 'failures:\\n\\n---- parser::trims stdout ----\\nleft != right\\n'\n\
         exit 101",
    );
    config.pre_launch = Some("echo building".into());
    let mut states = Vec::new();
    let run = run(&config, dir.path(), |run, _| {
        if states.last() != Some(run.state()) {
            states.push(run.state().clone());
        }
    });
    assert_eq!(run.state(), &RunState::Exited { code: Some(101) });
    assert!(states.contains(&RunState::Building), "{states:?}");
    let id = |name| TestId::new("src/lib.rs", ["parser", name]);
    assert_eq!(run.status(&id("reads")), Some(TestStatus::Passed));
    assert_eq!(run.failed(), [id("trims")]);
    let output = run.test_output(&id("trims")).unwrap().text();
    assert_eq!(output, "left != right\n");
    let all = run.output().text();
    assert!(all.starts_with("building\n"), "{all}");
    assert!(all.contains("running 2 tests"), "{all}");
}

#[test]
fn a_build_that_fails_runs_no_tests() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = cargo(dir.path(), "echo 'test late ... ok'");
    config.pre_launch = Some("sh -c 'echo broken; exit 3'".into());
    let run = run(&config, dir.path(), |_, _| {});
    assert_eq!(run.state(), &RunState::Exited { code: Some(3) });
    assert_eq!(run.output().text(), "broken\n");
    assert_eq!(run.counts().known(), 0);
}

#[test]
fn stop_ends_the_stubborn_too() {
    let dir = tempfile::tempdir().unwrap();
    // What the tests started ignores a polite request and holds the output.
    let config = cargo(
        dir.path(),
        "trap '' INT TERM\necho 'test first ... ok'\nsh -c 'trap \"\" INT TERM; sleep 60' &\nsleep 60",
    );
    let started = Instant::now();
    let run = run(&config, dir.path(), |run, process| {
        if run.counts().passed == 1 {
            process.stop();
        }
    });
    assert_eq!(run.state(), &RunState::Exited { code: None });
    assert_eq!(run.counts().passed, 1);
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "{:?}",
        started.elapsed()
    );
}
