use crate::model::manifests::json;
use crate::{RunSpec, TestRunner, split_command_line};

fn name(program: &str) -> &str {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    file.strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".cmd"))
        .unwrap_or(file)
}

pub(in crate::model) fn has(args: &[String], options: &[&str]) -> bool {
    args.iter()
        .any(|a| options.contains(&a.split_once('=').map_or(a.as_str(), |p| p.0)))
}

fn direct(program: &str, args: &[String]) -> Option<(TestRunner, usize)> {
    let first = args.first().map(String::as_str);
    let at = |n: usize| args.get(n).map(String::as_str);
    match name(program) {
        "go" if first == Some("test") && !has(args, &["-c", "-list", "-fuzz"]) => {
            Some((TestRunner::Go, 1 + go_change(&args[1..]).map_or(0, |p| p.1)))
        }
        "pytest" | "py.test" => Some((TestRunner::Pytest, 0)),
        "uv" | "poetry" if first == Some("run") && at(1) == Some("pytest") => {
            Some((TestRunner::Pytest, 2))
        }
        p if p
            .strip_prefix("python")
            .is_some_and(|s| s.chars().all(|c| c.is_ascii_digit() || c == '.'))
            && first == Some("-m")
            && at(1) == Some("pytest") =>
        {
            Some((TestRunner::Pytest, 2))
        }
        "node" => {
            let mut value = false;
            for (i, arg) in args.iter().enumerate() {
                if std::mem::take(&mut value) {
                    continue;
                }
                if arg == "--test" {
                    return Some((TestRunner::Node, i + 1));
                }
                if !arg.starts_with('-')
                    || matches!(arg.as_str(), "--" | "-e" | "-p" | "--eval" | "--print")
                {
                    break;
                }
                value = matches!(
                    arg.as_str(),
                    "--import"
                        | "--loader"
                        | "--experimental-loader"
                        | "--require"
                        | "-r"
                        | "--conditions"
                        | "-C"
                        | "--test-global-setup"
                        | "--env-file"
                );
            }
            None
        }
        "vitest"
            if !matches!(
                first,
                Some("watch" | "bench" | "list" | "dev" | "init" | "related" | "typecheck")
            ) =>
        {
            Some((TestRunner::Vitest, usize::from(first == Some("run"))))
        }
        "jest" => Some((TestRunner::Jest, 0)),
        "npx" | "pnpm" | "yarn" | "bunx" if matches!(first, Some("vitest" | "jest")) => {
            let (runner, n) = direct(&args[0], &args[1..])?;
            Some((runner, n + 1))
        }
        _ => None,
    }
}

pub(super) fn script_start(spec: &RunSpec) -> Option<usize> {
    if !matches!(name(&spec.program), "npm" | "pnpm" | "yarn" | "bun") {
        return None;
    }
    let at = usize::from(spec.args.first()?.as_str() == "run");
    if name(&spec.program) == "bun" && at == 0 {
        return None;
    }
    (spec.args.get(at)? == "test")
        .then_some(at + 1 + usize::from(spec.args.get(at + 1).is_some_and(|s| s == "--")))
}

pub(super) fn start(spec: &RunSpec) -> Option<usize> {
    script_start(spec).or_else(|| direct(&spec.program, &spec.args).map(|p| p.1))
}

pub(super) fn recognize(spec: &mut RunSpec) -> Option<(TestRunner, usize, Vec<String>, bool)> {
    let mut fixed = Vec::new();
    let mut selectable = true;
    let (runner, offset) = if let Some(mut offset) = script_start(spec) {
        if spec.args.iter().any(|s| {
            matches!(
                s.split('=').next(),
                Some("--workspace" | "--workspaces" | "-w" | "--filter" | "--prefix" | "--cwd")
            )
        }) {
            return None;
        }
        let package = json(&spec.cwd, "package.json")?;
        let command = package["scripts"]["test"].as_str()?;
        if command.contains(['&', '|', ';', '\n', '\r', '<', '>', '`', '$', '#']) {
            return None;
        }
        let (program, args) = split_command_line(command).ok()?;
        let (runner, n) = direct(&program, &args)?;
        fixed = args;
        // A script cannot have a positional file or name taken out by a rerun.
        selectable =
            super::selection::options(&fixed[n..], runner).is_some_and(|kept| kept == fixed[n..]);
        if name(&spec.program) == "npm" && spec.args[offset - 1] != "--" {
            if offset != spec.args.len() {
                return None;
            }
            spec.args.insert(offset, "--".into());
            offset += 1;
        }
        (runner, offset)
    } else {
        direct(&spec.program, &spec.args)?
    };
    fixed.extend_from_slice(&spec.args[script_start(spec).unwrap_or(0)..]);
    if has(
        &fixed,
        &[
            "--help",
            "-h",
            "--version",
            "--watch",
            "--watchAll",
            "--listTests",
            "--collect-only",
            "--co",
        ],
    ) {
        return None;
    }
    let conflict = match runner {
        TestRunner::Node => has(&fixed, &["--test-reporter", "--test-reporter-destination"]),
        TestRunner::Jest => has(
            &fixed,
            &["--outputFile", "--output-file", "--json", "--reporters"],
        ),
        TestRunner::Vitest => {
            has(
                &fixed,
                &["--outputFile", "--outputFile.json", "--output-file"],
            ) || fixed.iter().any(|a| a == "--reporter=json")
                || fixed.windows(2).any(|w| w == ["--reporter", "json"])
        }
        TestRunner::Pytest => has(&fixed, &["--junitxml", "--junit-xml"]),
        _ => false,
    };
    (!conflict).then_some((runner, offset, fixed, selectable))
}

/// Go resolves package arguments from -C and requires it before any other test flag.
fn go_change(args: &[String]) -> Option<(&str, usize)> {
    let first = args.first()?.trim_start_matches('-');
    if first == "C" {
        Some((args.get(1)?, 2))
    } else {
        first.strip_prefix("C=").map(|s| (s, 1))
    }
}

pub(in crate::model) fn go_folder(spec: &RunSpec) -> std::path::PathBuf {
    let offset = script_start(spec).unwrap_or(1);
    spec.args
        .get(offset..)
        .and_then(go_change)
        .map_or_else(|| spec.cwd.clone(), |(dir, _)| spec.cwd.join(dir))
}
