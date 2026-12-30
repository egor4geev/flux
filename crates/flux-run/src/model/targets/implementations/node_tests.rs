use std::path::Path;

use crate::api::TestRunner;
use crate::model::command::split_command_line;
use crate::model::manifests::{folders, json, package_manager, relative};
use crate::model::targets::NodeTests;

impl NodeTests {
    /// What runs the tests of `path`: the runner whose functions it takes in, else the one the
    /// nearest `package.json` has. None — nothing does.
    pub(in crate::model::targets) fn of(
        root: &Path,
        path: &Path,
        imported: Option<TestRunner>,
    ) -> Option<Self> {
        let mut nearest = None;
        for folder in folders(root, path) {
            let Some(package) = json(folder, "package.json") else {
                continue;
            };
            nearest.get_or_insert(folder);
            // `node --test` needs neither a package nor a script.
            let runner = match imported {
                Some(TestRunner::Node) => Some(TestRunner::Node),
                Some(runner) => has(&package, runner).then_some(runner),
                None => chosen(&package),
            };
            if let Some(runner) = runner {
                return Self::new(runner, root, folder, &package);
            }
        }
        // The package is somewhere above the project.
        let folder = nearest.or_else(|| (imported == Some(TestRunner::Node)).then_some(root))?;
        let package = json(folder, "package.json").unwrap_or_default();
        Self::new(imported?, root, folder, &package)
    }

    fn new(
        runner: TestRunner,
        root: &Path,
        folder: &Path,
        package: &serde_json::Value,
    ) -> Option<Self> {
        let options = match runner {
            TestRunner::Node => scripts(package).find_map(node_options).unwrap_or_default(),
            _ => Vec::new(),
        };
        Some(Self {
            runner,
            folder: relative(root, folder)?,
            manager: package_manager(root, folder),
            options,
        })
    }
}

/// The runner whose functions are there without an import. When there are several, the script `test`
/// tells which is in use.
fn chosen(package: &serde_json::Value) -> Option<TestRunner> {
    let runners = [TestRunner::Jest, TestRunner::Vitest];
    let test = package["scripts"]["test"].as_str().unwrap_or_default();
    runners
        .into_iter()
        .find(|runner| runs(test, *runner))
        .or_else(|| runners.into_iter().find(|runner| has(package, *runner)))
}

fn has(package: &serde_json::Value, runner: TestRunner) -> bool {
    ["dependencies", "devDependencies"]
        .iter()
        .any(|list| package[*list].get(program(runner)).is_some())
        || scripts(package).any(|script| runs(script, runner))
}

fn runs(script: &str, runner: TestRunner) -> bool {
    script
        .split(|char: char| char.is_whitespace() || ";&|()".contains(char))
        .any(|word| word == program(runner))
}

fn scripts(package: &serde_json::Value) -> impl Iterator<Item = &str> {
    package["scripts"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, script)| script.as_str())
}

pub(in crate::model::targets) fn program(runner: TestRunner) -> &'static str {
    match runner {
        TestRunner::Vitest => "vitest",
        TestRunner::Jest => "jest",
        _ => "node",
    }
}

/// What `node` needs to read the project's files, by the script that runs its tests:
/// `node --import tsx --test`. `tsx --test` is the same with `tsx` for `node`.
fn node_options(script: &str) -> Option<Vec<String>> {
    let (program, args) = split_command_line(script).ok()?;
    let test = args.iter().position(|arg| arg == "--test")?;
    let mut options = match program.as_str() {
        "node" => Vec::new(),
        "tsx" => vec!["--import".to_string(), "tsx".to_string()],
        _ => return None,
    };
    let own = &args[..test];
    if own.iter().any(|arg| arg.contains(['&', ';', '|'])) {
        return None;
    }
    options.extend(own.iter().filter(|arg| *arg != "--watch").cloned());
    Some(options)
}
