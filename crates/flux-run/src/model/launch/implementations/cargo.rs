//! `cargo test`: every target is run whatever fails, and cargo names the program of each target.

use crate::api::{RunSpec, TestId, TestRunner};

/// `cargo … test …`, with what makes its output complete.
pub(super) fn recognize(mut spec: RunSpec) -> Option<(TestRunner, RunSpec)> {
    let program = spec.program.rsplit(['/', '\\']).next()?;
    if program.strip_suffix(".exe").unwrap_or(program) != "cargo" {
        return None;
    }
    let own = &spec.args[..own_arguments(&spec.args)];
    let command = subcommand(own).filter(|&at| own[at] == "test" || own[at] == "t")?;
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

/// Where cargo is told what to do: after its own keys and `+nightly`.
fn subcommand(args: &[String]) -> Option<usize> {
    const WITH_VALUE: [&str; 4] = ["--color", "--config", "-C", "-Z"];
    let mut value = false;
    args.iter().position(|arg| {
        if std::mem::take(&mut value) {
            return false;
        }
        value = WITH_VALUE.contains(&arg.as_str());
        !arg.starts_with(['-', '+'])
    })
}

/// Where the arguments of cargo end and those of the tests begin.
fn own_arguments(args: &[String]) -> usize {
    args.iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len())
}

/// The names go to the test programs in place of those that were there, each to be matched whole;
/// a program that has no such test runs nothing. What else the programs are told stays.
pub(super) fn ask_for(spec: &mut RunSpec, tests: &[TestId]) {
    let end = own_arguments(&spec.args);
    let keys = keys(spec.args.get(end + 1..).unwrap_or_default());
    spec.args.truncate(end);
    spec.args.push("--".to_string());
    spec.args.extend(keys);
    spec.args.push("--exact".to_string());
    spec.args
        .extend(tests.iter().map(|test| test.path.join("::")));
}

/// The arguments of the test programs without the names of tests.
fn keys(args: &[String]) -> Vec<String> {
    const WITH_VALUE: [&str; 7] = [
        "--color",
        "--format",
        "--logfile",
        "--shuffle-seed",
        "--skip",
        "--test-threads",
        "-Z",
    ];
    let mut value = false;
    let is_key = |arg: &&String| {
        if std::mem::take(&mut value) {
            return true;
        }
        value = WITH_VALUE.contains(&arg.as_str());
        arg.starts_with('-') && *arg != "--exact"
    };
    args.iter().filter(is_key).cloned().collect()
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
        let failed = launch
            .only(&[TestId::new("src/lib.rs", ["parser", "reads"])])
            .unwrap();
        assert_eq!(
            failed.spec.args[5..],
            ["--", "--nocapture", "--exact", "parser::reads"]
        );
        assert_eq!(failed.command, launch.command);
    }

    #[test]
    fn the_failed_tests_run_the_way_all_did() {
        let command = "cargo test -- --ignored parser --test-threads 1 --exact --skip slow";
        let failed = [TestId::new("src/lib.rs", ["parser", "reads"])];
        let once = launch(command).unwrap().only(&failed).unwrap();
        let keys = ["--ignored", "--test-threads", "1", "--skip", "slow"];
        let names = ["--exact", "parser::reads"];
        assert_eq!(once.spec.args[3..], [&["--"][..], &keys, &names].concat());
        assert_eq!(once.only(&failed).unwrap().spec, once.spec);
    }

    #[test]
    fn the_subcommand_is_found_among_the_keys() {
        for command in [
            "cargo +nightly test",
            "cargo --color always -q t --lib",
            "cargo --config net.offline=true test parser",
        ] {
            assert!(launch(command).is_some(), "{command}");
        }
    }

    #[test]
    fn other_commands_are_not_tests() {
        for command in [
            "cargo run",
            "cargo test --no-run",
            "make test",
            "cargo run -- test",
            "cargo run --bin test",
            "cargo build -p t",
            "cargo --color test run",
        ] {
            assert!(launch(command).is_none(), "{command}");
        }
    }
}
