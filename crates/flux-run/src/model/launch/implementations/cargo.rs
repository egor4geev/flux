//! `cargo test`: every target is run whatever fails, and cargo names the program of each target.

use crate::api::{RunSpec, TestId, TestRunner};

/// `cargo … test …`, with what makes its output complete.
pub(super) fn recognize(mut spec: RunSpec) -> Option<(TestRunner, RunSpec)> {
    let program = spec.program.rsplit(['/', '\\']).next()?;
    let program = program.strip_suffix(".exe").unwrap_or(program);
    let end = own_arguments(&spec.args);
    let command = spec.args[..end]
        .iter()
        .position(|arg| arg == "test" || arg == "t")?;
    if program != "cargo" {
        return None;
    }
    let own = &spec.args[..end];
    let has = |name: &str| own.iter().any(|arg| arg.split('=').next() == Some(name));
    if has("--no-run") || has("--help") || has("-h") {
        return None;
    }
    let mut extra = Vec::new();
    if !has("--no-fail-fast") {
        extra.push("--no-fail-fast".to_string());
    }
    if !has("--message-format") {
        extra.push("--message-format=json-render-diagnostics".to_string());
    }
    spec.args.splice(command + 1..command + 1, extra);
    Some((TestRunner::Cargo, spec))
}

/// Where the arguments of cargo end and those of the tests begin.
fn own_arguments(args: &[String]) -> usize {
    args.iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len())
}

/// The names go to the test programs, each to be matched whole; one that has no such test runs
/// nothing.
pub(super) fn ask_for(spec: &mut RunSpec, tests: &[TestId]) {
    let end = own_arguments(&spec.args);
    spec.args.truncate(end);
    spec.args.extend(["--".to_string(), "--exact".to_string()]);
    spec.args
        .extend(tests.iter().map(|test| test.path.join("::")));
}

#[cfg(test)]
mod tests {
    use crate::api::{RunConfig, TestId, TestLaunch};
    use crate::model::launch::test_launch;

    fn launch(command: &str) -> Option<TestLaunch> {
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = command.into();
        test_launch(&config, &std::env::temp_dir()).unwrap()
    }

    #[test]
    fn cargo_test_tells_more_than_it_is_asked() {
        let launch = launch("cargo test -p orbit -- --nocapture").unwrap();
        assert_eq!(
            launch.spec.args,
            [
                "test",
                "--no-fail-fast",
                "--message-format=json-render-diagnostics",
                "-p",
                "orbit",
                "--",
                "--nocapture"
            ]
        );
        assert_eq!(launch.command, "cargo test -p orbit -- --nocapture");
        let failed = launch.only(&[TestId::new("src/lib.rs", ["parser", "reads"])]);
        assert_eq!(failed.spec.args[5..], ["--", "--exact", "parser::reads"]);
        assert_eq!(failed.command, launch.command);
    }

    #[test]
    fn other_commands_are_not_tests() {
        for command in [
            "cargo run",
            "cargo test --no-run",
            "make test",
            "cargo run -- test",
        ] {
            assert!(launch(command).is_none(), "{command}");
        }
    }
}
