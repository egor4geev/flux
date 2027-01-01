use super::commands;
use crate::{TestId, TestLaunch, TestRunner};
use std::path::Path;

/// Keep known flag/value pairs together and refuse to guess the arity of an
/// extension flag. A value after an unknown flag could itself be a test path.
pub(super) fn options(args: &[String], runner: TestRunner) -> Option<Vec<String>> {
    let mut kept = Vec::new();
    let mut iter = args.iter().peekable();
    while let Some(arg) = iter.next() {
        if arg == "--" || runner == TestRunner::Go && matches!(arg.as_str(), "-args" | "--args") {
            break;
        }
        if !arg.starts_with('-') {
            continue;
        }
        let (raw, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), false), |(k, _)| (k, true));
        let key = if runner == TestRunner::Go && raw.starts_with("--") {
            &raw[1..]
        } else {
            raw
        };
        let filter = match runner {
            TestRunner::Go => matches!(key, "-run" | "-test.run"),
            TestRunner::Pytest => matches!(key, "-k" | "-m" | "--deselect"),
            TestRunner::Node => matches!(key, "--test-name-pattern" | "--test-skip-pattern"),
            _ => matches!(
                key,
                "-t" | "--testNamePattern"
                    | "--test-name-pattern"
                    | "--testPathPatterns"
                    | "--testPathPattern"
            ),
        };
        if filter {
            if !inline {
                iter.next()?;
            }
            continue;
        }
        if (runner == TestRunner::Pytest && key.starts_with("-k"))
            || (matches!(runner, TestRunner::Jest | TestRunner::Vitest)
                && (key.starts_with("-t") || key == "--runTestsByPath"))
        {
            continue;
        }
        kept.push(arg.clone());
        if inline {
            continue;
        }
        if runner == TestRunner::Pytest && key == "--cov" {
            if iter.peek().is_some_and(|next| !next.starts_with('-')) {
                kept.push(iter.next()?.clone());
            }
        } else if takes_value(runner, key) {
            kept.push(iter.next()?.clone());
        } else if matches!(key, "--bail" | "-b")
            && matches!(runner, TestRunner::Jest | TestRunner::Vitest)
        {
            if iter.peek().is_some_and(|s| s.parse::<usize>().is_ok()) {
                kept.push(iter.next()?.clone());
            }
        } else if !switch(runner, key) {
            return None;
        }
    }
    Some(kept)
}

fn switch(runner: TestRunner, key: &str) -> bool {
    match runner {
        TestRunner::Go => matches!(
            key,
            "-json"
                | "-v"
                | "-short"
                | "-failfast"
                | "-cover"
                | "-race"
                | "-benchmem"
                | "-trimpath"
                | "-work"
                | "-x"
                | "-a"
                | "-buildvcs"
                | "-modcacherw"
                | "-fullpath"
        ),
        TestRunner::Pytest => {
            matches!(
                key,
                "--verbose"
                    | "--quiet"
                    | "--showlocals"
                    | "--disable-warnings"
                    | "--strict-markers"
                    | "--strict-config"
                    | "--exitfirst"
                    | "--no-header"
                    | "--no-summary"
                    | "--cache-clear"
                    | "--lf"
                    | "--last-failed"
                    | "--ff"
                    | "--failed-first"
            ) || key
                .strip_prefix('-')
                .is_some_and(|s| !s.is_empty() && s.chars().all(|c| "vsxql".contains(c)))
                || key
                    .strip_prefix("-n")
                    .is_some_and(|n| matches!(n, "auto" | "logical") || n.parse::<u32>().is_ok())
                || key.starts_with("-W")
                || key.starts_with("-r")
        }
        TestRunner::Node => matches!(
            key,
            "--test-only"
                | "--experimental-test-coverage"
                | "--experimental-strip-types"
                | "--enable-source-maps"
                | "--no-warnings"
                | "--test-force-exit"
        ),
        _ => matches!(
            key,
            "--run"
                | "--verbose"
                | "--json"
                | "--testLocationInResults"
                | "--runInBand"
                | "-i"
                | "--silent"
                | "--coverage"
                | "--ci"
                | "--colors"
                | "--no-color"
                | "--passWithNoTests"
                | "--no-cache"
                | "--detectOpenHandles"
                | "--forceExit"
                | "--no-file-parallelism"
                | "--globals"
                | "--no-isolate"
                | "--updateSnapshot"
                | "-u"
        ),
    }
}

const JS: &[&str] = &[
    "-c",
    "--config",
    "--root",
    "--project",
    "--environment",
    "--pool",
    "--maxWorkers",
    "--minWorkers",
    "--max-workers",
    "--min-workers",
    "--reporter",
    "--testEnvironment",
    "--env",
    "--testTimeout",
    "--timeout",
    "--dir",
    "--mode",
    "--exclude",
    "--testPathIgnorePatterns",
    "--rootDir",
    "--cacheDirectory",
    "--setupFiles",
    "--selectProjects",
    "--testMatch",
    "--testRegex",
    "--test-timeout",
    "--hookTimeout",
    "--shard",
    "--coverageDirectory",
    "-w",
    "--coverageReporters",
    "--retry",
    "--coverage.provider",
    "--sequence.seed",
];

const NODE: &[&str] = &[
    "--test-global-setup",
    "--test-concurrency",
    "--test-timeout",
    "--test-shard",
    "--import",
    "-r",
    "--require",
    "--loader",
    "--experimental-loader",
    "--env-file",
    "--conditions",
    "--test-reporter-destination",
];

const PYTEST: &[&str] = &[
    "-p",
    "-o",
    "-c",
    "-r",
    "-n",
    "-W",
    "--reruns",
    "--reruns-delay",
    "--log-cli-level",
    "--durations-min",
    "--rootdir",
    "--override-ini",
    "--tb",
    "--capture",
    "--maxfail",
    "--ignore",
    "--ignore-glob",
    "--basetemp",
    "--durations",
    "--color",
    "--log-level",
    "--confcutdir",
    "--junit-prefix",
    "--timeout",
    "--cov-report",
    "--import-mode",
    "--assert",
    "--show-capture",
    "--log-file",
];

const GO: &[&str] = &[
    "-C",
    "-cpuprofile",
    "-memprofile",
    "-blockprofile",
    "-mutexprofile",
    "-trace",
    "-outputdir",
    "-tags",
    "-count",
    "-timeout",
    "-parallel",
    "-p",
    "-cpu",
    "-coverprofile",
    "-coverpkg",
    "-ldflags",
    "-gcflags",
    "-mod",
    "-modfile",
    "-overlay",
    "-shuffle",
    "-vet",
    "-skip",
    "-benchtime",
    "-bench",
    "-o",
    "-covermode",
    "-exec",
    "-buildmode",
    "-asmflags",
    "-pkgdir",
    "-toolexec",
    "-pgo",
    "-run",
];

// Keep the values of flags even when they look like a file or another flag.
fn takes_value(runner: TestRunner, key: &str) -> bool {
    let keys: &[&str] = match runner {
        TestRunner::Go => GO,
        TestRunner::Pytest => PYTEST,
        TestRunner::Node => NODE,
        _ => JS,
    };
    keys.contains(&key)
}

fn escaped(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if r"\.+*?()|[]{}^$".contains(c) {
            out.push('\\')
        }
        out.push(c);
    }
    out
}

fn file(launch: &TestLaunch, test: &TestId) -> String {
    let path = launch.root.join(&test.scope);
    let folder = if launch.runner == TestRunner::Go {
        commands::go_folder(&launch.spec)
    } else {
        launch.spec.cwd.clone()
    };
    let path = path.strip_prefix(&folder).unwrap_or(&path);
    let name = path.to_string_lossy().replace('\\', "/");
    if name.is_empty() {
        ".".into()
    } else if name.starts_with('-')
        || launch.runner == TestRunner::Go && !Path::new(&name).is_absolute() && name != "."
    {
        format!("./{name}")
    } else {
        name
    }
}

fn node_id(test: &TestId, mut file: String) -> String {
    for name in &test.path {
        if !name.starts_with('[') {
            file.push_str("::")
        }
        file.push_str(name);
    }
    file
}

// Node flattens paths with spaces. A skip pattern for children of "p" also
// matches a top-level test called "p other". Those names cannot be disambiguated.
pub(in crate::model) fn node_conflict(tests: &[TestId]) -> bool {
    use std::collections::HashSet;
    let selected: HashSet<_> = tests
        .iter()
        .map(|t| (&t.scope, t.path.as_slice()))
        .collect();
    let mut parents = std::collections::HashMap::new();
    for test in tests {
        for end in 1..test.path.len() {
            if selected.contains(&(&test.scope, &test.path[..end])) {
                parents
                    .entry(&test.scope)
                    .or_insert_with(HashSet::new)
                    .insert(test.path[..end].join(" "));
            }
        }
    }
    for test in tests {
        let Some(names) = parents.get(&test.scope) else {
            continue;
        };
        let mut prefix = String::new();
        for segment in &test.path {
            for c in segment.chars() {
                if c == ' ' && names.contains(&prefix) {
                    return true;
                }
                prefix.push(c);
            }
            prefix.push(' ');
        }
    }
    false
}

// A dynamic t.test needs the enclosing test to run. Selecting its parent
// also selects all siblings, so explicitly skip unrequested branches.
fn skip_siblings(tests: &[TestId]) -> Option<String> {
    let mut skip = Vec::new();
    for parent in tests {
        let n = parent.path.len();
        let mut allowed = Vec::new();
        for child in tests {
            if child.scope == parent.scope && child.path.starts_with(&parent.path) {
                for end in n + 1..=child.path.len() {
                    allowed.push(escaped(&child.path[n..end].join(" ")));
                }
            }
        }
        if !allowed.is_empty() {
            let name = escaped(&parent.path.join(" "));
            skip.push(format!("^{name} (?!(?:{})$)", allowed.join("|")));
        }
    }
    (!skip.is_empty()).then(|| skip.join("|"))
}

pub(super) fn ask_for(launch: &mut TestLaunch, tests: &[TestId]) -> Option<()> {
    let offset = commands::start(&launch.spec)?;
    let runner = launch.runner;
    if runner == TestRunner::Node && node_conflict(tests) {
        return None;
    }
    let mut args = options(&launch.spec.args[offset..], runner)?;
    let separator =
        runner != TestRunner::Go && launch.spec.args[offset..].iter().any(|a| a == "--");
    let mut files = Vec::new();
    let mut patterns = Vec::new();
    for test in tests {
        let file = file(launch, test);
        if runner == TestRunner::Pytest {
            files.push(node_id(test, file));
            continue;
        }
        if !files.contains(&file) {
            files.push(file)
        }
        if runner == TestRunner::Go
            && tests.iter().any(|other| {
                test.scope == other.scope
                    && test.path.len() < other.path.len()
                    && other.path.starts_with(&test.path)
            })
        {
            continue;
        }
        if runner == TestRunner::Go {
            patterns.push(
                test.path
                    .iter()
                    .map(|name| format!("^{}$", escaped(name)))
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        } else {
            let prefix = if runner == TestRunner::Vitest {
                " ?"
            } else {
                ""
            };
            patterns.push(format!("^{prefix}{}$", escaped(&test.path.join(" "))));
        }
    }
    if runner != TestRunner::Pytest {
        let flag = match runner {
            TestRunner::Go => "-run",
            TestRunner::Node => "--test-name-pattern",
            _ => "-t",
        };
        args.extend([flag.into(), patterns.join("|")]);
        if runner == TestRunner::Node
            && let Some(skip) = skip_siblings(tests)
        {
            args.extend(["--test-skip-pattern".into(), skip]);
        }
        if runner == TestRunner::Jest {
            args.push("--runTestsByPath".into())
        }
    }
    // A trailing optional value must not eat the first selected test.
    if separator || runner == TestRunner::Pytest && args.last().is_some_and(|arg| arg == "--cov") {
        args.push("--".into())
    }
    args.extend(files);
    if runner == TestRunner::Go
        && let Some(tail) = launch.spec.args[offset..]
            .iter()
            .position(|a| matches!(a.as_str(), "-args" | "--args" | "--"))
    {
        args.extend_from_slice(&launch.spec.args[offset + tail..]);
    }
    launch.spec.args.truncate(offset);
    launch.spec.args.extend(args);
    Some(())
}
