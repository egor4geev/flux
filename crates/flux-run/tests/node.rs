//! The real `node --test` with the reporter Flux gives it: whether Node takes its address differs
//! between the systems. On a machine without Node there is nothing to check.

use std::process::Command;

use flux_run::{RunConfig, RunState, TestId, TestProcess, TestRun, TestStatus, test_launch};
use futures::StreamExt;
use futures::executor::block_on;

const TESTS: &str = r#"import assert from "node:assert";
import { describe, it } from "node:test";

describe("sum", () => {
    it("adds", () => assert.equal(1 + 1, 2));
    it("fails", () => {
        assert.equal(1 + 1, 3);
    });
});
"#;

/// Reporters of one's own came with Node 18.15 and 19.6.
fn takes_reporters() -> bool {
    Command::new("node")
        .args(["--test-reporter=tap", "--version"])
        .output()
        .is_ok_and(|told| told.status.success())
}

#[test]
fn node_loads_the_reporter() {
    if !takes_reporters() {
        eprintln!("skipped: no Node that takes reporters");
        return;
    }
    let dir = tempfile::Builder::new()
        .prefix("мой проект #1 ")
        .tempdir()
        .unwrap();
    std::fs::write(dir.path().join("sum.test.mjs"), TESTS).unwrap();
    let mut config = RunConfig::new_project("proj-1", "Tests");
    config.command = "node --test sum.test.mjs".into();
    let launch = test_launch(&config, dir.path()).unwrap().expect("a runner");
    let mut run = TestRun::new(&launch);
    let (_process, mut events) = TestProcess::spawn(launch).unwrap();
    block_on(async {
        while let Some(batch) = events.next().await {
            batch.into_iter().for_each(|event| run.apply(event));
        }
    });
    let told = run.output().text();
    let id = |name| TestId::new("sum.test.mjs", ["sum", name]);
    assert_eq!(run.state(), &RunState::Exited { code: Some(1) }, "{told}");
    assert_eq!(run.status(&id("adds")), Some(TestStatus::Passed), "{told}");
    assert_eq!(run.failed(), [id("fails")], "{told}");
    // The trace names the file as a URL.
    let place = run.place(&id("fails")).expect("a place in the trace");
    assert_eq!(place.path, dir.path().join("sum.test.mjs"));
    assert_eq!(place.line, Some(7));
}
