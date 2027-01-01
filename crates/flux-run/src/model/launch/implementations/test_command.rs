use std::path::Path;

use super::{cargo, commands};
use crate::api::{RunConfig, RunError, TestCommand, TestId, TestLaunch, TestRunner};
use crate::model::command::resolve_spec;

/// The command of `config` when it is a run of tests, for `tests` only when they are given: what a
/// debugger starts. `Err` — it isn't known how to name these tests to it.
pub fn test_command(
    config: &RunConfig,
    root: &Path,
    tests: &[TestId],
) -> Result<Option<TestCommand>, RunError> {
    let found = recognize(config, root)?;
    if tests.is_empty() {
        return Ok(found.map(|(launch, keys, _)| TestCommand {
            runner: launch.runner,
            spec: launch.spec,
            keys,
        }));
    }
    let (launch, keys, _) = found.ok_or(RunError::TestsNotSelectable)?;
    let launch = launch.only(tests).ok_or(RunError::TestsNotSelectable)?;
    Ok(Some(TestCommand {
        runner: launch.runner,
        spec: launch.spec,
        keys,
    }))
}

/// The run of tests as it is written, where its keys go, and all the arguments of the runner: a
/// script of the project has some of them.
pub(super) fn recognize(
    config: &RunConfig,
    root: &Path,
) -> Result<Option<(TestLaunch, usize, Vec<String>)>, RunError> {
    let mut spec = resolve_spec(config, root)?;
    let mut script = Vec::new();
    let mut script_selectable = true;
    let (runner, keys, args) = match cargo::recognize(&spec) {
        Some(keys) => (TestRunner::Cargo, keys, spec.args.clone()),
        None => {
            let Some((runner, keys, args, selectable)) = commands::recognize(&mut spec) else {
                return Ok(None);
            };
            script_selectable = selectable;
            if commands::script_start(&spec).is_some() {
                script.clone_from(&args);
            }
            (runner, keys, args)
        }
    };
    let launch = TestLaunch {
        runner,
        script,
        script_selectable,
        root: root.to_owned(),
        spec,
        command: config.display_command(),
        report: None,
        tests: Vec::new(),
    };
    Ok(Some((launch, keys, args)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn debugged(command: &str, tests: &[TestId]) -> Result<Option<Vec<String>>, RunError> {
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = command.into();
        let found = test_command(&config, &std::env::temp_dir(), tests)?;
        Ok(found.map(|command| command.spec.args))
    }

    #[test]
    fn the_chosen_tests_run_alone_and_nothing_is_added() {
        let one = |scope: &str, path: &[&str]| TestId::new(scope, path.iter().copied());
        for (command, test, args) in [
            (
                "cargo test -p orbit -- --nocapture old",
                one("src/lib.rs", &["parser", "reads"]),
                "test -p orbit -- --nocapture --exact parser::reads",
            ),
            (
                "go test ./...",
                one("svc", &["TestTable", "small"]),
                "test -run ^TestTable$/^small$ ./svc",
            ),
            (
                "python3 -m pytest",
                one("tests/test_a.py", &["TestA", "test_b"]),
                "-m pytest tests/test_a.py::TestA::test_b",
            ),
            (
                "npx vitest",
                one("src/a.test.ts", &["sum", "adds"]),
                "vitest -t ^ ?sum adds$ src/a.test.ts",
            ),
            (
                "npx jest",
                one("src/a.test.js", &["sum", "adds"]),
                "jest -t ^sum adds$ --runTestsByPath src/a.test.js",
            ),
            (
                "node --test",
                one("a.test.mjs", &["sum"]),
                "--test --test-name-pattern ^sum$ a.test.mjs",
            ),
        ] {
            let found = debugged(command, &[test]).unwrap().unwrap();
            assert_eq!(found.join(" "), args, "{command}");
        }
    }

    #[test]
    fn a_command_without_a_choice_stays_as_it_is_written() {
        for command in [
            "cargo test --lib",
            "pytest -x",
            "npx vitest run",
            "go test ./...",
        ] {
            let args = debugged(command, &[]).unwrap().unwrap().join(" ");
            assert!(command.ends_with(&args), "{command}: {args}");
        }
        assert_eq!(debugged("cargo run", &[]), Ok(None));
        let test = [TestId::new("src/lib.rs", ["reads"])];
        let refused = Err(RunError::TestsNotSelectable);
        assert_eq!(debugged("cargo run", &test), refused);
        assert_eq!(debugged("npx jest --unknown option", &test), refused);
    }
}
