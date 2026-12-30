use std::path::Path;

use super::{
    cargo,
    commands::{self, has},
    selection,
};
use crate::api::{RunConfig, RunError, TestId, TestLaunch, TestRunner};
use crate::model::command::resolve_spec;

/// Recognizes the command and reads its manifests outside the UI thread.
pub fn test_launch(config: &RunConfig, root: &Path) -> Result<Option<TestLaunch>, RunError> {
    let mut spec = resolve_spec(config, root)?;
    let mut report = None;
    let mut script = Vec::new();
    let mut script_selectable = true;
    let runner = if let Some((runner, cargo)) = cargo::recognize(spec.clone()) {
        spec = cargo;
        runner
    } else {
        let Some((runner, offset, args, selectable)) = commands::recognize(&mut spec) else {
            return Ok(None);
        };
        script_selectable = selectable;
        if commands::script_start(&spec).is_some() {
            script.clone_from(&args);
        }
        let mut flags = Vec::new();
        match runner {
            TestRunner::Go => {
                if !has(&args, &["-json", "--json"]) {
                    flags.push("-json".into())
                }
            }
            TestRunner::Node => flags.push("--test-reporter=flux-reporter.cjs".into()),
            TestRunner::Pytest | TestRunner::Vitest | TestRunner::Jest => {
                // Reserve the name only. The process owns the actual file for the duration of a run.
                let temp = tempfile::Builder::new()
                    .prefix("flux-report-")
                    .rand_bytes(24)
                    .tempfile()
                    .map_err(|e| RunError::Io(e.to_string()))?;
                let path = temp.path().display();
                match runner {
                    TestRunner::Pytest => {
                        flags.extend([
                            "-v".into(),
                            "-o".into(),
                            "verbosity_test_cases=1".into(),
                            format!("--junitxml={path}"),
                        ]);
                        if !has(&args, &["--color"]) {
                            flags.push("--color=yes".into())
                        }
                    }
                    TestRunner::Vitest => {
                        if !args.iter().any(|a| a == "run" || a == "--run") {
                            flags.push("--run".into())
                        }
                        if !args
                            .iter()
                            .any(|a| a == "--reporter=verbose" || a == "verbose")
                        {
                            flags.push("--reporter=verbose".into())
                        }
                        flags.extend([
                            "--reporter=json".into(),
                            format!("--outputFile.json={path}"),
                        ]);
                    }
                    _ => flags.extend([
                        "--verbose".into(),
                        "--json".into(),
                        format!("--outputFile={path}"),
                        "--testLocationInResults".into(),
                    ]),
                }
                report = Some(temp.path().to_owned());
            }
            TestRunner::Cargo => unreachable!(),
        }
        spec.args.splice(offset..offset, flags);
        runner
    };
    Ok(Some(TestLaunch {
        runner,
        script,
        script_selectable,
        root: root.to_owned(),
        spec,
        command: config.display_command(),
        report,
        tests: vec![],
    }))
}

impl TestLaunch {
    /// Everything the runner is given: a filter in a script narrows the run as one in the command.
    pub(in crate::model) fn arguments(&self) -> Vec<String> {
        [self.script.as_slice(), &self.spec.args].concat()
    }

    pub(crate) fn can_select(&self) -> bool {
        self.script_selectable
            && (self.runner == TestRunner::Cargo
                || commands::start(&self.spec).is_some_and(|n| {
                    selection::options(&self.spec.args[n..], self.runner).is_some()
                }))
    }

    /// Build an exact retry, or decline when a switch may consume the next file.
    pub fn only(&self, tests: &[TestId]) -> Option<Self> {
        if !self.script_selectable || tests.is_empty() || tests.iter().any(|t| t.path.is_empty()) {
            return None;
        }
        let mut launch = self.clone();
        launch.tests = tests.to_vec();
        match self.runner {
            TestRunner::Cargo => cargo::ask_for(&mut launch.spec, tests),
            _ => selection::ask_for(&mut launch, tests)?,
        }
        Some(launch)
    }

    /// Name filters apply to every file. Avoid their cross product on a multi-file retry.
    pub(crate) fn parts(&self) -> Option<Vec<Self>> {
        if self.tests.len() < 2 || matches!(self.runner, TestRunner::Cargo | TestRunner::Pytest) {
            return Some(vec![self.clone()]);
        }
        let mut groups = std::collections::BTreeMap::new();
        for test in &self.tests {
            groups
                .entry(&test.scope)
                .or_insert_with(Vec::new)
                .push(test.clone());
        }
        groups
            .into_values()
            .map(|tests| self.only(&tests))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn launch(command: &str) -> Option<TestLaunch> {
        let mut config = RunConfig::new_project("id", "test");
        config.command = command.into();
        test_launch(&config, &std::env::temp_dir()).unwrap()
    }
    #[test]
    fn actual_subcommands_only() {
        for command in [
            "go run test",
            "node main.js --test",
            "python3 -m unittest tests",
            "npx unrelated jest",
            "vitest bench",
            "node --test --test-reporter=tap",
            "pytest --junitxml=user.xml",
            "jest --outputFile=user.json",
            "vitest --reporter=json",
        ] {
            assert!(launch(command).is_none(), "{command}")
        }
        for command in [
            "go test",
            "node --import tsx --test",
            "npx vitest run",
            "yarn jest",
            "pnpm vitest",
            "bunx jest",
            "uv run pytest",
            "poetry run pytest",
            "../.venv/bin/python -m pytest",
            "python3 -m pytest",
            "vitest --reporter=dot",
        ] {
            assert_eq!(launch(command).unwrap().command, command)
        }
    }

    #[test]
    fn retry_replaces_names_but_preserves_user_options() {
        let test = TestId::new("pkg", ["TestA", "a+b$"]);
        let launch_go = launch("go test -tags integration -run old ./...").unwrap();
        let other = TestId::new("b", ["TestB"]);
        let selection = launch_go.only(&[test, other]).unwrap();
        let parts = selection.parts().unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(
            parts[1].spec.args,
            [
                "test",
                "-json",
                "-tags",
                "integration",
                "-run",
                r"^TestA$/^a\+b\$$",
                "./pkg"
            ]
        );
        let selection = launch("python3 -m pytest -k old --tb short old.py")
            .unwrap()
            .only(&[
                TestId::new("a.py", ["TestFoo", "test_a", "[a b]"]),
                TestId::new("b.py", ["test_b"]),
            ])
            .unwrap();
        assert!(selection.spec.args.ends_with(&[
            "--tb".into(),
            "short".into(),
            "a.py::TestFoo::test_a[a b]".into(),
            "b.py::test_b".into()
        ]));
        for command in [
            "npx jest --project x -t old old.js",
            "pnpm vitest run --project x -t old old.js",
            "node --import tsx --test --test-name-pattern old old.js",
        ] {
            let tests = [
                TestId::new("a.js", ["f", "-(a)/$"]),
                TestId::new("b.js", ["other"]),
            ];
            let selection = launch(command).unwrap().only(&tests).unwrap();
            let parts = selection.parts().unwrap();
            assert_eq!(parts.len(), 2);
            let args = &parts[0].spec.args;
            assert!(args.contains(&"x".into()) || args.contains(&"tsx".into()));
            assert!(
                !args
                    .iter()
                    .any(|a| a == "old" || a == "old.js" || a == "^other$" || a == "^ ?other$")
            );
            assert!(args.iter().any(|a| a.ends_with(r"f -\(a\)/\$$")));
            assert_eq!(parts[0].only(&tests[..1]).unwrap().spec, parts[0].spec);
        }
    }

    #[test]
    fn package_scripts_must_call_a_single_runner() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = RunConfig::new_project("id", "test");
        for script in [
            "jest && echo ok",
            "node --test; echo done",
            "npm test",
            "other test",
            "vitest",
            "jest",
            "node --test",
        ] {
            let package = serde_json::json!({"scripts":{"test":script}});
            std::fs::write(dir.path().join("package.json"), package.to_string()).unwrap();
            for cmd in [
                "npm test",
                "npm run test",
                "pnpm test",
                "yarn test",
                "bun run test",
            ] {
                config.command = cmd.into();
                let launch = test_launch(&config, dir.path()).unwrap();
                assert_eq!(
                    launch.is_some(),
                    matches!(script, "vitest" | "jest" | "node --test")
                );
                if let Some(launch) = launch {
                    assert_eq!(launch.command, cmd);
                    if script == "vitest" {
                        assert!(launch.spec.args.contains(&"--run".into()))
                    }
                    if cmd.starts_with("npm") {
                        assert!(launch.spec.args.contains(&"--".into()))
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod review {
    use super::*;
    #[test]
    fn option_values_survive_retries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("sub")).unwrap();
        let mut config = RunConfig::new_project("id", "test");
        for (command, pair) in [
            ("pytest -W ignore a.py", ["-W", "ignore"]),
            ("pytest --reruns 3 a.py", ["--reruns", "3"]),
            (
                "pytest --log-cli-level INFO a.py",
                ["--log-cli-level", "INFO"],
            ),
            (
                "go test --tags integration ./...",
                ["--tags", "integration"],
            ),
            ("go test -cpuprofile c.out ./...", ["-cpuprofile", "c.out"]),
            ("jest -w 4 a.test.js", ["-w", "4"]),
            (
                "jest --coverageReporters text",
                ["--coverageReporters", "text"],
            ),
            ("vitest --retry 2", ["--retry", "2"]),
            (
                "vitest --coverage.provider v8",
                ["--coverage.provider", "v8"],
            ),
            ("vitest --sequence.seed 7", ["--sequence.seed", "7"]),
            (
                "node --conditions dev --test --test-global-setup setup.js",
                ["--test-global-setup", "setup.js"],
            ),
        ] {
            config.command = command.into();
            let launch = test_launch(&config, root).unwrap().unwrap();
            let spec = launch.only(&[TestId::new("x", ["test_x"])]).unwrap().spec;
            assert!(spec.args.windows(2).any(|w| w == pair), "{command}");
        }
        let call = |command: &str, test: TestId| {
            let mut cfg = config.clone();
            cfg.command = command.into();
            test_launch(&cfg, root).unwrap().unwrap().only(&[test])
        };
        let go = call("go test -C sub .", TestId::new("sub", ["TestS"])).unwrap();
        assert_eq!(
            go.spec.args,
            ["test", "-C", "sub", "-json", "-run", "^TestS$", "."]
        );
        let test = TestId::new("b.test.js", ["one"]);
        let jest = call("jest --bail a.test.js", test.clone()).unwrap();
        assert!(!jest.spec.args.contains(&"a.test.js".into()));
        assert!(jest.spec.args.contains(&"--bail".into()));
        assert!(call("jest --unknown option a.test.js", test).is_none());
    }

    #[test]
    fn dynamic_node_subtest_excludes_siblings() {
        let mut config = RunConfig::new_project("id", "test");
        config.command = "node --conditions dev --test".into();
        let launch = test_launch(&config, &std::env::temp_dir())
            .unwrap()
            .unwrap();
        let tests = [
            TestId::new("a.mjs", ["p"]),
            TestId::new("a.mjs", ["p", "c+"]),
            TestId::new("a.mjs", ["p", "z"]),
        ];
        let retry = launch.only(&tests).unwrap();
        assert!(retry.spec.args.ends_with(&[
            "--test-name-pattern".into(),
            r"^p$|^p c\+$|^p z$".into(),
            "--test-skip-pattern".into(),
            r"^p (?!(?:c\+|z)$)".into(),
            "a.mjs".into(),
        ]));
        assert_eq!(retry.only(&tests).unwrap().spec, retry.spec);
    }

    #[test]
    fn vitest_project_reporters_do_not_hide_tests_and_native_bun_stays_native() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("package.json"),
            r#"{"scripts":{"test":"vitest"}}"#,
        )
        .unwrap();
        let mut config = RunConfig::new_project("id", "test");
        config.command = "bun test".into();
        assert!(test_launch(&config, root).unwrap().is_none());
        std::fs::write(
            root.join("vitest.config.ts"),
            "export default { test: { reporters: ['dot'] } }",
        )
        .unwrap();
        for cmd in ["bun run test", "vitest run", "npm test"] {
            config.command = cmd.into();
            let launch = test_launch(&config, root).unwrap().unwrap();
            assert!(launch.spec.args.contains(&"--reporter=json".into()));
            assert!(launch.spec.args.contains(&"--reporter=verbose".into()));
        }
    }

    #[test]
    fn unknown_script_options_disable_only_retries() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = RunConfig::new_project("id", "test");
        config.command = "npm test".into();
        for script in ["vitest run --typecheck", "jest --logHeapUsage"] {
            std::fs::write(
                dir.path().join("package.json"),
                serde_json::json!({"scripts":{"test":script}}).to_string(),
            )
            .unwrap();
            let launch = test_launch(&config, dir.path()).unwrap().unwrap();
            assert!(launch.report.is_some());
            assert!(!launch.can_select());
            assert!(launch.only(&[TestId::new("x.test.js", ["x"])]).is_none());
        }
    }

    #[test]
    fn ambiguous_node_prefix_cannot_be_retried() {
        let mut config = RunConfig::new_project("id", "test");
        config.command = "node --test".into();
        let launch = test_launch(&config, &std::env::temp_dir())
            .unwrap()
            .unwrap();
        let tests = [
            TestId::new("x.js", ["p"]),
            TestId::new("x.js", ["p", "c"]),
            TestId::new("x.js", ["p other"]),
        ];
        assert!(launch.only(&tests).is_none());
        let mut run = crate::TestRun::new(&launch);
        for test in tests {
            run.apply(crate::TestEvent::Finished(crate::TestResult {
                test,
                status: crate::TestStatus::Failed,
                time: None,
                place: None,
            }));
        }
        run.apply(crate::TestEvent::State(crate::RunState::Exited {
            code: Some(1),
        }));
        assert!(!run.can_rerun_failed());
    }

    #[test]
    fn compact_pytest_flags_and_optional_coverage() {
        for flag in ["-sv", "-xvs", "-n4", "-nauto", "--cov", "--cov pkg"] {
            let mut cfg = RunConfig::new_project("id", "test");
            cfg.command = format!("pytest {flag} -k foo");
            let launch = test_launch(&cfg, &std::env::temp_dir()).unwrap().unwrap();
            let tests = [TestId::new("t.py", ["test_foo"])];
            let retry = launch.only(&tests).unwrap();
            let args = retry.spec.args.join(" ");
            assert!(!args.contains("-k foo"));
            let want = if flag == "--cov" { "--cov --" } else { flag };
            assert!(args.ends_with(&format!("{want} t.py::test_foo")), "{args}");
            assert_eq!(retry.only(&tests).unwrap().spec, retry.spec);
        }
    }
}
