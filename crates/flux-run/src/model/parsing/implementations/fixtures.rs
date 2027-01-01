use crate::model::parsing::{Paths, RunParser, clean, parser};
use crate::{RunConfig, RunState, TestEvent, TestId, TestRun, TestStatus, test_launch};
use std::time::Instant;

fn replay(
    dir: &str,
    command: &str,
    output: &str,
    report: Option<&str>,
    counts: [usize; 3],
    failed: TestId,
    line: u32,
) {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    std::fs::create_dir(root.join(dir)).unwrap();
    if dir == "api" || dir == "site" {
        let file = root.join(&failed.scope);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    if dir == "gosvc" {
        std::fs::write(root.join(dir).join("go.mod"), "module example.com/orbit").unwrap();
    }
    let mut config = RunConfig::new_project("test", "test");
    config.command = command.into();
    config.cwd = Some(dir.into());
    let launch = test_launch(&config, root).unwrap().unwrap();
    let replace = |s: &str| {
        s.replace(
            "/private/tmp/flux-12/rundemo/orbit",
            &root.to_string_lossy().replace('\\', "/"),
        )
    };
    let output = replace(output);
    let report = report.map(replace);
    for chunk in [usize::MAX, 1, 3] {
        let mut reader = parser(&launch);
        let mut run = TestRun::new(&launch);
        let mut events = vec![];
        let mut whole = false;

        for (i, s) in output.lines().enumerate() {
            let line = match chunk {
                1 => clean(s, false),
                3 => format!("\x1b[31m{s}\x1b[0m"),
                _ => s.into(),
            };
            reader.line(&line, Instant::now(), &mut events);
            if i % chunk == chunk - 1 {
                for e in events.drain(..) {
                    whole |= e == TestEvent::Whole(failed.scope.clone());
                    run.apply(e)
                }
            }
        }
        let live =
            run.counts().known() > 0 || events.iter().any(|e| matches!(e, TestEvent::Finished(_)));
        reader.end(report.as_deref(), &mut events);
        for e in events {
            whole |= e == TestEvent::Whole(failed.scope.clone());
            run.apply(e)
        }
        run.apply(TestEvent::State(RunState::Exited { code: Some(1) }));
        let c = run.counts();
        assert_eq!(
            [c.passed, c.failed, c.skipped],
            counts,
            "{:?}",
            run.failed()
        );
        assert!(live && whole, "live={live} whole={whole}");
        assert_eq!(run.status(&failed), Some(TestStatus::Failed));
        assert_eq!(run.place(&failed).and_then(|p| p.line), Some(line));
        assert!(run.test_output(&failed).is_some());
        if dir == "py" {
            assert_eq!(run.place(&failed).unwrap().path, root.join(&failed.scope));
            assert!(!run.test_output(&failed).unwrap().text().contains("#x1B"));
        }
        assert!(run.time(&failed).is_some());
    }
}

#[test]
fn go() {
    replay(
        "gosvc",
        "go test ./...",
        include_str!("../../../../tests/fixtures/go-json.txt"),
        None,
        [2, 2, 1],
        TestId::new("gosvc", ["TestTable", "large_numbers"]),
        18,
    );
}
#[test]
fn pytest() {
    replay(
        "py",
        ".venv/bin/python -m pytest",
        include_str!("../../../../tests/fixtures/pytest-v.txt"),
        Some(include_str!("../../../../tests/fixtures/pytest-junit.xml")),
        [4, 1, 1],
        TestId::new("py/tests/test_orbit.py", ["test_negative"]),
        16,
    );
}
#[test]
fn vitest() {
    replay(
        "site",
        "npx vitest run",
        include_str!("../../../../tests/fixtures/vitest-verbose.txt"),
        Some(include_str!("../../../../tests/fixtures/vitest-out.json")),
        [2, 1, 1],
        TestId::new("site/src/price.test.ts", ["price", "shows two digits"]),
        10,
    );
}
#[test]
fn jest() {
    replay(
        "api",
        "npx jest",
        include_str!("../../../../tests/fixtures/jest-loc.txt"),
        Some(include_str!("../../../../tests/fixtures/jest-loc.json")),
        [1, 1, 1],
        TestId::new("api/src/route.test.js", ["route", "drops the query"]),
        9,
    );
}
#[test]
fn node() {
    replay(
        "web",
        "node --test",
        include_str!("../../../../tests/fixtures/node.txt"),
        None,
        [2, 1, 1],
        TestId::new("web/test/slug.test.mjs", ["slug", "drops signs"]),
        11,
    );
}

#[test]
fn cargo_and_project_links() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("a.rs"), "").unwrap();
    let mut config = RunConfig::new_project("test", "test");
    config.command = "cargo test".into();
    let launch = test_launch(&config, root).unwrap().unwrap();
    let mut reader = parser(&launch);
    for line in [
        " --> a.rs:1:2",
        "a.rs:1: AssertionError",
        "at func (a.rs:1:2)",
        "a.rs:\x1b[1m1:2\x1b[0m",
        "a.rs:1:2: error",
    ] {
        assert!(reader.output(line).contains("\x1b]8;;file://"), "{line}");
    }
    assert!(!reader.output("../missing.rs:1:2").contains("file://"));
    let mut run = TestRun::new(&launch);
    let mut events = vec![];
    let now = Instant::now();
    for (i, line) in [
        "     Running unittests a.rs (target/debug/deps/test)",
        "running 1 test",
        "test a ... FAILED",
        "---- a stdout ----",
        "",
        "thread 'a' panicked at a.rs:1:2:",
        "",
        "failures:",
        "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out",
    ]
    .iter()
    .enumerate()
    {
        reader.line(
            line,
            now + std::time::Duration::from_secs(i as u64),
            &mut events,
        );
    }
    for event in events {
        run.apply(event)
    }
    let test = TestId::new("a.rs", ["a"]);
    assert_eq!(run.time(&test), Some(std::time::Duration::from_secs(1)));
    assert_eq!(run.place(&test).unwrap().column, Some(2));
    assert_eq!(
        clean(run.test_output(&test).unwrap().text(), false),
        "thread 'a' panicked at a.rs:1:2:\n"
    );
}

#[test]
fn a_project_in_a_folder_with_spaces() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("my project (1)");
    std::fs::create_dir_all(root.join("api")).unwrap();
    std::fs::write(root.join("api/a.test.js"), "").unwrap();
    let mut config = RunConfig::new_project("test", "test");
    config.command = "npx jest".into();
    config.cwd = Some("api".into());
    let launch = test_launch(&config, &root).unwrap().unwrap();
    let paths = Paths::new(&launch);
    let file = root.join("api").join("a.test.js");
    // As the system writes it, with `/` on Windows too, and as a URL.
    for spelling in [
        file.display().to_string(),
        file.to_string_lossy().replace('\\', "/"),
        flux_platform::path_style::file_url(&file),
    ] {
        let trace = format!("    at Object.toEqual ({spelling}:9:29)");
        let place = paths.place(&trace, &paths.cwd, "").unwrap();
        assert_eq!(place.path, file);
        assert_eq!((place.line, place.column), (Some(9), Some(29)));
        let shown = parser(&launch).output(&trace);
        assert!(shown.contains("a.test.js:9:29\x1b\\"), "{shown:?}");
        assert_eq!(clean(&shown, false), trace);
    }
}

/// The names in a trace that a space or a bracket would cut: a helper's folder, a copy of a module.
#[test]
fn files_with_spaces_and_brackets_in_their_names() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shop");
    let names = [
        "my tests/helper.js",
        "tests/helper.js",
        "a (copy).test.mjs",
        "it's/two  spaces.js",
        "(shop)/cart.js",
        "src (copy)/a.js",
        "my lib (1)/deep/b.js",
    ];
    for name in names {
        let file = root.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "").unwrap();
    }
    let mut config = RunConfig::new_project("test", "test");
    config.command = "npx jest".into();
    let launch = test_launch(&config, &root).unwrap().unwrap();
    let paths = Paths::new(&launch);
    let place = |text: &str| {
        let place = paths.place(text, &paths.cwd, "src/a.test.js");
        place.map(|place| (place.path, place.line))
    };
    for name in names {
        let file = root.join(name);
        for spelling in [
            file.display().to_string(),
            file.to_string_lossy().replace('\\', "/"),
            flux_platform::path_style::file_url(&file),
        ] {
            for trace in [
                format!("    at Object.toEqual ({spelling}:9:29)"),
                format!("    at {spelling}:9:29"),
            ] {
                assert_eq!(place(&trace), Some((file.clone(), Some(9))), "{trace}");
                let shown = parser(&launch).output(&trace);
                let link = shown.split("\x1b\\").nth(1).unwrap_or_default();
                assert!(link.starts_with(&spelling), "{shown:?}");
                assert_eq!(clean(&shown, false), trace);
            }
        }
    }
    // Not from the disk itself: the longer name is tried once the shorter one names nothing.
    for (trace, name) in [
        (" ❯ a (copy).test.mjs:9:29", "a (copy).test.mjs"),
        ("Error at it's/two  spaces.js:9", "it's/two  spaces.js"),
        ("failed: (shop)/cart.js:9", "(shop)/cart.js"),
    ] {
        assert_eq!(place(trace), Some((root.join(name), Some(9))), "{trace}");
    }
    // The file is there or its line is left for another one.
    let trace = "at a (webpack/none.js:3:1)\nat b (tests/helper.js:9:1)";
    assert_eq!(place(trace), Some((root.join("tests/helper.js"), Some(9))));
    let text = "see my tests/none.js:3 and 12.5:30";
    assert_eq!(parser(&launch).output(text), text);
}

/// A library's assertion throws from its own folder, above the test's line in the trace.
#[test]
fn a_failure_is_in_the_project_and_not_in_a_library() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("my project (1)");
    std::fs::create_dir_all(root.join("api")).unwrap();
    let mut config = RunConfig::new_project("test", "test");
    config.command = "npx jest".into();
    config.cwd = Some("api".into());
    let paths = Paths::new(&test_launch(&config, &root).unwrap().unwrap());
    let place = |text: &str, test: &str| paths.place(text, &paths.cwd, test);
    let library = root.join("api/node_modules/@testing-library/dom/dist/config.js");
    for test in [
        "api/src/a.test.js",
        "api/app/(auth)/(.)photo/[id]/a.test.js",
        "api/my tests/it's a (copy).test.js",
    ] {
        let file = root.join(test);
        let relative = test.strip_prefix("api/").unwrap();
        for (library, file) in [
            (library.display().to_string(), file.display().to_string()),
            (
                library.to_string_lossy().replace('\\', "/"),
                file.to_string_lossy().replace('\\', "/"),
            ),
            ("node_modules/expect/index.js".into(), relative.into()),
            (
                r"node_modules\expect\index.js".into(),
                relative.replace('/', r"\"),
            ),
        ] {
            let trace = format!(
                "Error: Unable to find\n    at getError ({library}:37:19)\n    at {library}:76:38\n    \
                 at Object.getByText ({file}:6:10)\n    at run ({library}:9:1)"
            );
            let found = place(&trace, test).unwrap();
            assert_eq!(found.path, root.join(test), "{trace}");
            assert_eq!((found.line, found.column), (Some(6), Some(10)));
        }
        let trace = format!("    at getError ({}:37:19)", library.display());
        assert_eq!(place(&trace, test), None);
    }
    // The database isn't running: only the library's lines are in the text.
    let text =
        "E   connection refused\n\n.venv/lib/python3.12/site-packages/django/db/base.py:279: ";
    assert_eq!(place(text, "api/test_a.py"), None);
}

#[test]
fn filtered_duplicate_and_partial_results() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = RunConfig::new_project("test", "test");
    std::fs::write(dir.path().join("x.test.ts"), "").unwrap();
    config.command = "npx vitest run -t sample".into();
    let launch = test_launch(&config, dir.path()).unwrap().unwrap();
    let mut reader = parser(&launch);
    let mut events = vec![];
    for line in [
        "× x.test.ts > sample 1ms",
        "✓ x.test.ts > sample 0ms",
        "↓ x.test.ts > other",
    ] {
        reader.line(line, Instant::now(), &mut events);
    }
    reader.end(Some("{\"testResults\":["), &mut events);
    let mut run = TestRun::new(&launch);
    for event in events {
        assert!(!matches!(event, TestEvent::Whole(_)));
        run.apply(event);
    }
    assert_eq!(run.counts().failed, 1);
    assert_eq!(run.counts().known(), 1);
}

/// ▶ at a test that is skipped in the code: the runner leaves out the others with the same word.
#[test]
fn a_skipped_test_that_was_asked_for_is_in_the_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("x.test.ts"), "").unwrap();
    let asked = TestId::new("x.test.ts", ["cart", "is empty"]);
    let other = TestId::new("x.test.ts", ["cart", "adds"]);
    let case = |test: &TestId| {
        serde_json::json!({
            "status": "skipped", "ancestorTitles": [test.path[0]], "title": test.path[1],
        })
    };
    let report = serde_json::json!({ "testResults": [{
        "name": "x.test.ts", "status": "passed", "assertionResults": [case(&asked), case(&other)],
    }]});
    for (command, output) in [
        (
            "npx vitest run",
            "↓ x.test.ts > cart > is empty\n↓ x.test.ts > cart > adds",
        ),
        (
            "npx jest",
            "PASS x.test.ts\n  cart\n    ○ skipped is empty\n    ○ skipped adds",
        ),
    ] {
        let mut config = RunConfig::new_project("test", "test");
        config.command = format!("{command} -t 'cart is empty'");
        let mut launch = test_launch(&config, dir.path()).unwrap().unwrap();
        launch.tests = vec![asked.clone()];
        for report in [None, Some(report.to_string())] {
            let mut events = vec![];
            let mut reader = parser(&launch);
            for line in output.lines().filter(|_| report.is_none()) {
                reader.line(line, Instant::now(), &mut events);
            }
            reader.end(report.as_deref(), &mut events);
            let mut run = TestRun::new(&launch);
            events.into_iter().for_each(|event| run.apply(event));
            run.apply(TestEvent::State(RunState::Exited { code: Some(0) }));
            assert_eq!(run.status(&asked), Some(TestStatus::Skipped), "{command}");
            assert_eq!(run.counts().known(), 1, "{command}");
        }
    }
}

/// `npm test` doesn't show the filter of its script: the other tests keep their marks.
#[test]
fn a_filter_in_a_script_makes_the_run_partial() {
    for (script, whole) in [("go test ./...", true), ("go test -run One ./...", false)] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module example.com/x\n").unwrap();
        let package = serde_json::json!({ "scripts": { "test": script } });
        std::fs::write(dir.path().join("package.json"), package.to_string()).unwrap();
        let mut config = RunConfig::new_project("test", "test");
        config.command = "npm test".into();
        let launch = test_launch(&config, dir.path()).unwrap().unwrap();
        let mut events = vec![];
        parser(&launch).line(
            r#"{"Action":"pass","Package":"example.com/x"}"#,
            Instant::now(),
            &mut events,
        );
        let found = events.iter().any(|e| matches!(e, TestEvent::Whole(_)));
        assert_eq!(found, whole, "{script}: {events:?}");
    }
}

#[test]
fn parameters_and_class_are_separate_and_filters_are_partial() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = RunConfig::new_project("test", "test");
    config.command = "pytest -k axis".into();
    let launch = test_launch(&config, dir.path()).unwrap().unwrap();
    let mut reader = parser(&launch);
    let mut events = vec![];
    reader.line(
        "tests/test_a.py::TestOrbit::test_axis[a::b] PASSED",
        Instant::now(),
        &mut events,
    );
    reader.end(Some(r#"<testsuites><testsuite><testcase classname="tests.test_a.TestOrbit" name="test_axis[a::b]" time="0.5" /></testsuite></testsuites>"#),&mut events);
    let test = TestId::new("tests/test_a.py", ["TestOrbit", "test_axis", "[a::b]"]);
    let mut run = TestRun::new(&launch);
    for event in events {
        assert!(!matches!(event, TestEvent::Whole(_)));
        run.apply(event);
    }
    assert_eq!(run.time(&test), Some(std::time::Duration::from_millis(500)));
    assert_eq!(run.counts().known(), 1);
}

#[test]
fn pytest_uses_the_working_directory_even_with_a_nested_root() {
    let root = tempfile::tempdir().unwrap();
    let mut config = RunConfig::new_project("id", "test");
    config.command = "pytest back/tests/test_a.py".into();
    let launch = test_launch(&config, root.path()).unwrap().unwrap();
    let mut reader = parser(&launch);
    let mut events = vec![];
    for line in [
        "back/tests/test_a.py::ParserCase::test_u FAILED",
        "back/tests/test_a.py::test_bad FAILED",
        "front/tests/test_a.py::test_bad FAILED",
    ] {
        reader.line(line, Instant::now(), &mut events);
    }
    reader.end(Some(r#"<testsuites><testsuite>
<testcase classname="tests.test_a.ParserCase" name="test_u" time="0.5"><failure>back/tests/test_a.py:5: failed</failure></testcase>
<testcase classname="tests.test_a" name="test_bad" time="0.1"><failure>ambiguous</failure></testcase>
<testcase classname="" name="tests.test_broken"><error>import failed</error></testcase>
</testsuite></testsuites>"#),&mut events);
    let mut run = TestRun::new(&launch);
    for e in events {
        assert!(!matches!(e, TestEvent::Whole(_)));
        run.apply(e)
    }
    assert_eq!(run.counts().failed, 3);
    assert!(run.output().text().contains("import failed"));
    assert!(
        run.time(&TestId::new("back/tests/test_a.py", ["test_bad"]))
            .is_none()
    );
    assert_eq!(
        run.place(&TestId::new(
            "back/tests/test_a.py",
            ["ParserCase", "test_u"]
        ))
        .unwrap()
        .line,
        Some(5)
    );
}

#[test]
fn go_workspace_and_interrupted_packages() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    std::fs::create_dir(dir.join("svc")).unwrap();
    std::fs::create_dir(dir.join("svc/sub")).unwrap();
    std::fs::write(dir.join("go.work"), "go 1.21\nuse (\n ./svc // app\n)").unwrap();
    std::fs::write(dir.join("svc/go.mod"), "module example.com/svc").unwrap();
    for cmd in ["go test ./svc/...", "go test -C svc/sub ."] {
        let mut config = RunConfig::new_project("id", "test");
        config.command = cmd.into();
        let launch = test_launch(&config, dir).unwrap().unwrap();
        for (msg, end) in [
            ("panic: boom", true),
            ("panic: test timed out", true),
            ("x", false),
            ("x", true),
        ] {
            let mut reader = parser(&launch);
            let mut events = vec![];
            for action in ["run", "output", "fail"] {
                if action == "fail" && !end {
                    break;
                }
                let mut v = serde_json::json!({"Package":"example.com/svc/sub","Test":"TestA","Action":action});
                if action == "output" {
                    v["Output"] = msg.into()
                }
                reader.line(&v.to_string(), Instant::now(), &mut events);
            }
            reader.line(
                r#"{"Package":"example.com/svc/sub","Action":"fail"}"#,
                Instant::now(),
                &mut events,
            );
            assert!(events.contains(&TestEvent::Started(TestId::new("svc/sub", ["TestA"]))));
            assert_eq!(
                events.contains(&TestEvent::Whole("svc/sub".into())),
                end && msg == "x"
            );
        }
    }
}

#[test]
fn javascript_project_labels_file_and_hook_errors() {
    let root = tempfile::tempdir().unwrap();
    for name in ["a.test.js", "broken.test.js"] {
        std::fs::write(root.path().join(name), "").unwrap()
    }
    for (command, line) in [
        ("jest", "FAIL server  a.test.js"),
        ("vitest", " ✓  unit  a.test.js > g > ok 1ms"),
    ] {
        let mut config = RunConfig::new_project("id", "test");
        config.command = command.into();
        let launch = test_launch(&config, root.path()).unwrap().unwrap();
        let mut reader = parser(&launch);
        let mut events = vec![];
        reader.line(line, Instant::now(), &mut events);
        if command == "jest" {
            reader.line("  ● g › bad", Instant::now(), &mut events)
        } else {
            for s in [
                "⎯⎯ Failed Suites 1 ⎯⎯",
                " FAIL |unit| a.test.js > hook",
                "Error: hookfail",
                " ❯ missing.js:2:1",
                " ❯ a.test.js:4:50",
                " ❯ a.test.js:15:4",
                "⎯⎯⎯",
            ] {
                reader.line(s, Instant::now(), &mut events)
            }
        }
        reader.end(Some(r#"{"testResults":[{"name":"broken.test.js","assertionResults":[],"status":"failed","message":"import failed"}]}"#),&mut events);
        let mut run = TestRun::new(&launch);
        for event in events {
            run.apply(event)
        }
        assert_eq!(run.counts().failed, 2);
        assert!(!run.can_rerun_failed());
        assert!(launch.only(&run.failed()).is_none());
        let id = TestId::new("broken.test.js", [""; 0]);
        assert!(
            run.test_output(&id)
                .unwrap()
                .text()
                .contains("import failed")
        );
        if command == "vitest" {
            let id = TestId::new("a.test.js", [""; 0]);
            assert_eq!(run.place(&id).unwrap().line, Some(4));
            assert_eq!(
                run.status(&TestId::new("a.test.js", ["g", "ok"])),
                Some(TestStatus::Passed)
            );
        } else {
            assert_eq!(
                run.status(&TestId::new("a.test.js", ["g", "bad"])),
                Some(TestStatus::Failed)
            )
        }
    }
}

#[test]
fn quiet_pytest_and_xdist_agree_with_the_report() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let back = root.join("back");
    std::fs::create_dir_all(back.join("tests")).unwrap();
    std::fs::write(
        back.join("pyproject.toml"),
        "[tool.pytest.ini_options]\naddopts = \"-ra -q\"",
    )
    .unwrap();
    for file in ["tests/test_q.py", "tests/base.py"] {
        std::fs::write(back.join(file), "").unwrap();
    }
    let report = r#"<testsuites><testsuite>
<testcase classname="tests.test_q" name="test_ok" time="0.1" />
<testcase classname="tests.test_q.Child" name="test_bad" file="tests/base.py" line="1" time="0.2"><failure>back/tests/base.py:2: AssertionError</failure></testcase>
<testcase classname="tests.missing" name="test_absent" />
</testsuite></testsuites>"#;
    for command in ["pytest back", "pytest -n1 back"] {
        let mut cfg = RunConfig::new_project("id", "test");
        cfg.command = command.into();
        let launch = test_launch(&cfg, root).unwrap().unwrap();
        assert!(
            launch
                .spec
                .args
                .windows(2)
                .any(|p| p == ["-o", "verbosity_test_cases=1"])
        );
        let mut parser = parser(&launch);
        let mut events = vec![];
        parser.line(
            &format!("rootdir: {}", back.display()),
            Instant::now(),
            &mut events,
        );
        if command.contains("-n") {
            for line in [
                "[gw0] [ 50%] PASSED back/tests/test_q.py::test_ok ",
                "[gw1] [100%] FAILED back/tests/test_q.py::Child::test_bad ",
            ] {
                parser.line(line, Instant::now(), &mut events);
            }
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, TestEvent::Finished(_)))
                    .count(),
                2
            );
        } else {
            parser.line("back/tests/test_q.py .F", Instant::now(), &mut events);
        }
        parser.end(Some(report), &mut events);
        let mut run = TestRun::new(&launch);
        for event in events {
            run.apply(event)
        }
        assert_eq!(run.counts().known(), 2);
        let bad = TestId::new("back/tests/test_q.py", ["Child", "test_bad"]);
        assert_eq!(run.failed(), std::slice::from_ref(&bad));
        assert_eq!(run.place(&bad).unwrap().line, Some(2));
        assert_eq!(run.time(&bad).unwrap().as_millis(), 200);
    }
}

#[test]
fn pytest_prefers_exact_classnames_over_suffixes() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = RunConfig::new_project("id", "test");
    cfg.command = "pytest".into();
    let launch = test_launch(&cfg, dir.path()).unwrap().unwrap();
    let mut parser = parser(&launch);
    let mut events = vec![];
    for line in [
        "tests/test_x.py::test_x FAILED",
        "a/tests/test_x.py::test_x FAILED",
    ] {
        parser.line(line, Instant::now(), &mut events);
    }
    parser.end(Some(r#"<testsuites><testsuite>
<testcase classname="tests.test_x" name="test_x" time="0.1"><failure>tests/test_x.py:10: first</failure></testcase>
<testcase classname="a.tests.test_x" name="test_x" time="0.2"><failure>a/tests/test_x.py:20: second</failure></testcase>
</testsuite></testsuites>"#),&mut events);
    let mut run = TestRun::new(&launch);
    for e in events {
        run.apply(e)
    }
    assert_eq!(run.counts().failed, 2);
    for (file, line, text) in [
        ("tests/test_x.py", 10, "first"),
        ("a/tests/test_x.py", 20, "second"),
    ] {
        let id = TestId::new(file, ["test_x"]);
        assert_eq!(run.place(&id).unwrap().line, Some(line));
        assert!(run.test_output(&id).unwrap().text().contains(text));
        assert_eq!(run.time(&id).unwrap().as_millis(), u128::from(line) * 10);
    }
}
