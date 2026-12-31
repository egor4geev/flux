use serde_json::Value;

use crate::model::launching::{Artifact, CargoCommand, cargo_command, own};

/// Keys of `cargo run` and `cargo test` with a value after them.
const WITH_VALUE: &[&str] = &[
    "-p",
    "--package",
    "--exclude",
    "--bin",
    "--example",
    "--test",
    "--bench",
    "-F",
    "--features",
    "--manifest-path",
    "--lockfile-path",
    "--target",
    "--target-dir",
    "--artifact-dir",
    "--profile",
    "-j",
    "--jobs",
    "--color",
    "--config",
    "-C",
    "-Z",
];

/// Keys that choose among the programs of a package.
const TARGETS: &[&str] = &[
    "--lib",
    "--bin",
    "--bins",
    "--example",
    "--examples",
    "--test",
    "--tests",
    "--bench",
    "--benches",
    "--all-targets",
];

impl CargoCommand {
    pub(crate) fn of(args: &[String]) -> Option<Self> {
        let ours = own(args);
        let at = cargo_command(args)?;
        let command = match ours[at].as_str() {
            "run" | "r" => "build",
            "test" | "t" => "test",
            "bench" => "bench",
            _ => return None,
        };
        let tests = command != "build";
        let mut build = ours[..at].to_vec();
        build.push(command.to_string());
        let mut told = args.get(ours.len() + 1..).unwrap_or_default().to_vec();
        let mut filter = None;
        let mut next = at + 1;
        while let Some(arg) = ours.get(next) {
            next += 1;
            if WITH_VALUE.contains(&arg.as_str()) {
                build.push(arg.clone());
                build.extend(ours.get(next).cloned());
                next += 1;
            } else if arg == "--message-format" {
                next += 1;
            } else if arg.starts_with('-') {
                // Whatever fails, only one program is debugged.
                if !arg.starts_with("--message-format=") && arg != "--no-fail-fast" {
                    build.push(arg.clone());
                }
            } else if tests {
                filter = filter.or_else(|| Some(arg.clone()));
            } else {
                // From its first own word on everything is the program's.
                told = args[next - 1..].to_vec();
                break;
            }
        }
        if tests {
            build.push("--no-run".to_string());
        }
        let bench = (command == "bench").then(|| "--bench".to_string());
        build.push("--message-format=json-render-diagnostics".to_string());
        Some(Self {
            toolchain: (ours.first().filter(|arg| arg.starts_with('+'))).cloned(),
            tests,
            build,
            // Cargo ends with it itself: without it benchmarks run once, as tests.
            args: filter.into_iter().chain(told).chain(bench).collect(),
        })
    }

    /// The same command with `runner` in the place of its program, for `artifact` alone where the
    /// command names no targets: the tests in the documentation would run by themselves. `systems` —
    /// what the program may be built for, as the tables of cargo's settings name it. `runner` is a
    /// list of words or all of them in a line, whichever the project has.
    pub(crate) fn asking(
        &self,
        artifact: &Artifact,
        runner: &Value,
        systems: &[String],
    ) -> Vec<String> {
        let mut args = self.build.clone();
        args.retain(|arg| arg != "--no-run" && !arg.starts_with("--message-format="));
        let at = cargo_command(&args).unwrap_or(0);
        if !self.tests {
            args[at] = "run".to_string();
        }
        let chosen = |arg: &String| TARGETS.contains(&arg.split('=').next().unwrap_or(arg));
        if !args.iter().any(chosen) {
            let kind = artifact.kind.as_str();
            match kind {
                "bin" | "example" | "test" | "bench" => {
                    args.extend([format!("--{kind}"), artifact.name.clone()]);
                }
                _ => args.push("--lib".to_string()),
            }
        }
        for system in systems {
            let system = serde_json::json!(system);
            args.push("--config".to_string());
            args.push(format!("target.{system}.runner={runner}"));
        }
        args
    }

    /// What the tests are told besides: to print at once, and to run one by one, so that only one of
    /// them stands at a breakpoint.
    pub(crate) fn test_args(&self) -> Vec<String> {
        let mut args = self.args.clone();
        let has = |name: &str| {
            let inline = format!("{name}=");
            (self.args.iter()).any(|arg| arg == name || arg.starts_with(&inline))
        };
        if !has("--nocapture") && !has("--no-capture") {
            args.push("--nocapture".to_string());
        }
        if !has("--test-threads") {
            args.push("--test-threads=1".to_string());
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(command: &str) -> (String, String, bool) {
        let (_, args) = flux_run::split_command_line(command).unwrap();
        let taken = CargoCommand::of(&args).unwrap();
        let build = taken.build.join(" ");
        let format = " --message-format=json-render-diagnostics";
        let build = build.strip_suffix(format).unwrap().to_string();
        (build, taken.args.join(" "), taken.tests)
    }

    #[test]
    fn the_same_command_only_builds() {
        for (command, build, args) in [
            ("cargo run", "build", ""),
            (
                "cargo +nightly run --release -p app --bin tool --features a,b -- --port 80 run",
                "+nightly build --release -p app --bin tool --features a,b",
                "--port 80 run",
            ),
            (
                "cargo -q r --manifest-path api/Cargo.toml --target-dir out one two",
                "-q build --manifest-path api/Cargo.toml --target-dir out",
                "one two",
            ),
            ("cargo run --example demo", "build --example demo", ""),
            ("cargo run -q one --two -- x", "build -q", "one --two -- x"),
            ("cargo test", "test --no-run", ""),
            (
                "cargo test --lib --no-fail-fast parser -- --skip slow",
                "test --lib --no-run",
                "parser --skip slow",
            ),
            (
                "cargo t --message-format json --test launch",
                "test --test launch --no-run",
                "",
            ),
            (
                "cargo bench -p x sums",
                "bench -p x --no-run",
                "sums --bench",
            ),
        ] {
            let tests = build.contains("--no-run");
            let expected = (build.to_string(), args.to_string(), tests);
            assert_eq!(taken(command), expected, "{command}");
        }
        assert_eq!(CargoCommand::of(&["build".to_string()]), None);
        let nightly = CargoCommand::of(&["+nightly".into(), "run".into()]).unwrap();
        assert_eq!(nightly.toolchain.as_deref(), Some("+nightly"));
    }

    #[test]
    fn cargo_is_asked_about_one_program() {
        let asked = |command: &str, kind: &str| {
            let (_, args) = flux_run::split_command_line(command).unwrap();
            let artifact = Artifact {
                name: "app".into(),
                kind: kind.into(),
                source: "/p/src/main.rs".into(),
                manifest: "/p/Cargo.toml".into(),
                program: "/p/target/debug/app".into(),
                test: false,
                debuggable: true,
            };
            let systems = ["x-y".to_string()];
            let command = CargoCommand::of(&args).unwrap();
            let runner = serde_json::json!(["sh", "-c"]);
            command.asking(&artifact, &runner, &systems).join(" ")
        };
        let config = r#"--config target."x-y".runner=["sh","-c"]"#;
        for (command, kind, args) in [
            ("cargo run -- a", "bin", "run --bin app"),
            (
                "cargo +nightly -q run -p x --example app a",
                "example",
                "+nightly -q run -p x --example app",
            ),
            (
                "cargo test --workspace reads",
                "lib",
                "test --workspace --lib",
            ),
            ("cargo test", "test", "test --test app"),
            ("cargo t --tests", "test", "test --tests"),
            ("cargo bench --bench=app", "bench", "bench --bench=app"),
        ] {
            assert_eq!(
                asked(command, kind),
                format!("{args} {config}"),
                "{command}"
            );
        }
    }

    #[test]
    fn tests_print_at_once_one_by_one() {
        let told = |command: &str| {
            let (_, args) = flux_run::split_command_line(command).unwrap();
            CargoCommand::of(&args).unwrap().test_args().join(" ")
        };
        let alone = "--nocapture --test-threads=1";
        assert_eq!(told("cargo test reads"), format!("reads {alone}"));
        assert_eq!(
            told("cargo test -- --test-threads 4 --nocapture"),
            "--test-threads 4 --nocapture"
        );
    }
}
