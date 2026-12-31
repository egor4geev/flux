//! Runs of tests from a configuration to the results: a real process, its events, Stop.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use flux_run::{
    RunConfig, RunError, RunState, TestId, TestLaunch, TestProcess, TestRun, TestStatus,
    test_launch,
};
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
fn run(config: &RunConfig, root: &Path, seen: impl FnMut(&TestRun, &TestProcess)) -> TestRun {
    start(test_launch(config, root).unwrap().expect("a runner"), seen)
}

fn start(launch: TestLaunch, mut seen: impl FnMut(&TestRun, &TestProcess)) -> TestRun {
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
fn the_command_is_run_as_it_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = cargo(
        dir.path(),
        r#"for arg; do printf '%s\n' "$arg"; done; echo "$FLUX_RUN_TEST" >&2; printf '\377\n'"#,
    );
    let literal = r#"$(printf INJECTED) ; echo "not executed" && $HOME `pwd`"#;
    config.args.push(literal.into());
    config.env = [("FLUX_RUN_TEST".to_string(), "of its own".to_string())].into();
    let run = run(&config, dir.path(), |_, _| {});
    let output = run.output().text();
    for line in [literal, "of its own", "\u{fffd}"] {
        assert!(output.lines().any(|told| told == line), "{line}: {output}");
    }
}

#[test]
fn what_the_tests_left_behind_does_not_hold_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let config = cargo(dir.path(), "sleep 30 & echo 'test first ... ok'; exit 0");
    let started = Instant::now();
    let run = run(&config, dir.path(), |_, _| {});
    assert_eq!(run.state(), &RunState::Exited { code: Some(0) });
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn a_command_that_cannot_start_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let config = cargo(dir.path(), "exit 0");
    let mut launch = test_launch(&config, dir.path()).unwrap().unwrap();
    launch.spec.cwd.push("missing");
    let run = start(launch, |_, _| {});
    let failed = |state: &RunState| {
        matches!(
            state,
            RunState::Failed {
                error: RunError::SpawnFailed(_)
            }
        )
    };
    assert!(failed(run.state()), "{:?}", run.state());
}

#[test]
fn tests_wait_for_a_window_that_is_slower() {
    let dir = tempfile::tempdir().unwrap();
    // Far more than what may wait on the way.
    let config = cargo(dir.path(), "yes 'a line of the output' | head -n 200000");
    let mut batches = 0;
    let run = run(&config, dir.path(), |_, _| {
        batches += 1;
        if batches < 50 {
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    assert_eq!(run.state(), &RunState::Exited { code: Some(0) });
    assert!(run.output().text().ends_with("a line of the output\n"));
}

#[test]
fn a_group_goes_on_until_its_run_ends() {
    let dir = tempfile::tempdir().unwrap();
    let config = cargo(
        dir.path(),
        "echo '     Running unittests src/lib.rs (target/debug/deps/orbit-1)' >&2\n\
         echo 'running 2 tests'\n\
         echo 'test parser::reads ... ok'\n\
         sleep 0.3\n\
         echo 'test parser::trims ... ok'",
    );
    let group = TestId::new("src/lib.rs", ["parser"]);
    let mut launch = test_launch(&config, dir.path()).unwrap().unwrap();
    launch.tests = vec![group.clone()];
    let mut halfway = None;
    let run = start(launch, |run, _| {
        if run.counts().passed == 1 {
            halfway = Some(run.status(&group));
        }
    });
    assert_eq!(halfway, Some(Some(TestStatus::Running)));
    assert_eq!(run.status(&group), Some(TestStatus::Passed));

    // The test that was renamed since the last time fails the group no more.
    let gone = TestId::new("src/lib.rs", ["parser", "trimmed"]);
    let other = TestId::new("src/lib.rs", ["lexer", "reads"]);
    let mut results = flux_run::TestStatuses::default();
    results.set(&gone, Some(TestStatus::Failed));
    results.set(&other, Some(TestStatus::Failed));
    results.forget_gone(&run);
    assert_eq!(results.get(&group), None);
    assert_eq!(results.get(&other), Some(TestStatus::Failed));
}

#[test]
fn a_whole_run_forgets_the_tests_that_are_gone() {
    for (left_out, forgotten) in [(0, true), (3, false)] {
        let dir = tempfile::tempdir().unwrap();
        let config = cargo(
            dir.path(),
            &format!(
                "echo '     Running unittests src/lib.rs (target/debug/deps/orbit-1)' >&2\n\
                 echo 'running 1 test'\n\
                 echo 'test parser::trims ... ok'\n\
                 echo 'test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; {left_out} filtered out; finished in 0.00s'"
            ),
        );
        let run = run(&config, dir.path(), |_, _| {});
        let mut results = flux_run::TestStatuses::default();
        // Renamed since the last time; and one of a program that didn't run now.
        let gone = TestId::new("src/lib.rs", ["parser", "trimmed"]);
        let other = TestId::new("src/main.rs", ["starts"]);
        results.set(&gone, Some(TestStatus::Failed));
        results.set(&other, Some(TestStatus::Failed));
        results.forget_gone(&run);
        let known = (!forgotten).then_some(TestStatus::Failed);
        assert_eq!(results.get(&gone), known);
        assert_eq!(results.get(&other), Some(TestStatus::Failed));
    }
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

#[test]
fn stale_report_and_forged_links_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("pytest");
    std::fs::write(&file,"#!/bin/sh\nprintf '\\033]52;c;private\\007\\033]8;;file:///outside\\007show\\033]8;;\\007\\033[2J\\377end'\n").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = RunConfig::new_project("id", "test");
    config.command = file.to_string_lossy().to_string();
    let launch = test_launch(&config, root).unwrap().unwrap();
    let path = launch.report.clone().unwrap();
    std::fs::write(&path,r#"<testsuites><testsuite><testcase classname="test_x" name="test_old"/></testsuite></testsuites>"#).unwrap();
    let run = start(launch, |_, _| {});
    let _ = std::fs::remove_file(path);
    assert_eq!(run.counts().known(), 0);
    assert_eq!(run.output().text(), "show\u{fffd}end\n");
}

#[test]
fn links_and_agent_context_do_not_follow_symlinks_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = elsewhere.path().join("test_a.py");
    std::fs::write(&outside, "def test_sample():\n    print('outside')").unwrap();
    std::os::unix::fs::symlink(outside, root.join("test_a.py")).unwrap();
    let config = cargo(root, "echo 'test_a.py:1:2'");
    let result = run(&config, root, |_, _| {});
    assert_eq!(result.output().text(), "test_a.py:1:2\n");
    let id = TestId::new("test_a.py", ["test_sample"]);
    assert!(flux_run::locate_test(root, &id).is_none());
    assert!(
        !flux_run::failure_snapshot(&result.failure(&id), root)
            .text
            .contains("outside")
    );
}
