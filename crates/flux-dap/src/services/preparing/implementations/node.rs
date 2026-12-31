//! JavaScript and TypeScript: the command as it is, under js-debug. It comes into every Node.js the
//! command starts.

use std::path::PathBuf;

use flux_lsp::Install;
use flux_run::TestRunner;
use serde_json::{Value, json};

use crate::api::DebugError;
use crate::services::preparing::{Task, Told, browser};

/// A test may stand at a breakpoint for as long as it takes: more than any timer counts to.
const NO_LIMIT: &str = "2147483647";

pub(in crate::services::preparing) fn told(task: &Task) -> Result<Told, DebugError> {
    let mut arguments = json!({ "cwd": task.spec.cwd });
    let mut page = None;
    if !task.attaches() {
        let program = task.needs(&task.spec.program)?;
        // The scripts of `npx` and of the project's packages find it by themselves.
        task.needs("node")?;
        arguments["runtimeExecutable"] = program.to_string_lossy().into();
        arguments["runtimeArgs"] = command_args(task.spec.args.clone(), task.tests).into();
        arguments["env"] = task.env(&[]);
    }
    let entry = adapter(task)?;
    let filling = task.filling(Some(&entry))?;
    let node = task.own_node()?;
    if !task.attaches() {
        task.pre_launch()?;
        page = self::page(task);
    }
    Ok(Told {
        program: node.to_string_lossy().into_owned(),
        args: task.args(&filling),
        cwd: task.spec.cwd.clone(),
        arguments,
        page,
        shares_output: false,
        filling,
    })
}

fn adapter(task: &Task) -> Result<PathBuf, DebugError> {
    match &task.adapter.install {
        Some(recipe @ Install::GitHubArchive { .. }) => task.install(recipe, None),
        _ => Err(DebugError::NoAdapter),
    }
}

/// The command's arguments; tests run in one process and wait for the one who debugs them.
fn command_args(mut args: Vec<String>, tests: Option<(TestRunner, usize)>) -> Vec<String> {
    let Some((runner, at)) = tests else {
        return args;
    };
    let has = |names: &[&str]| {
        let name = |arg: &String| arg.split('=').next().unwrap_or_default().to_string();
        args.iter().any(|arg| names.contains(&name(arg).as_str()))
    };
    let mut keys = Vec::new();
    match runner {
        TestRunner::Vitest => {
            // Without a terminal it doesn't watch by itself; a script may ask it to.
            if !args.iter().any(|arg| arg == "run") && !has(&["--run"]) {
                keys.push("--run".to_string());
            }
            if !has(&["--file-parallelism", "--no-file-parallelism"]) {
                keys.push("--no-file-parallelism".to_string());
            }
            if !has(&["--test-timeout", "--testTimeout"]) {
                keys.push("--testTimeout=0".to_string());
            }
            if !has(&["--hook-timeout", "--hookTimeout"]) {
                keys.push("--hookTimeout=0".to_string());
            }
        }
        TestRunner::Jest => {
            if !has(&["--runInBand", "-i", "--maxWorkers", "-w"]) {
                keys.push("--runInBand".to_string());
            }
            if !has(&["--testTimeout"]) {
                keys.push(format!("--testTimeout={NO_LIMIT}"));
            }
        }
        _ => {}
    }
    let at = at.min(args.len());
    args.splice(at..at, keys);
    args
}

/// The page of a development server: the code of a Vue or a Svelte lives in the browser.
fn page(task: &Task) -> Option<Value> {
    let asked = (task.request.config.debug.as_ref()).and_then(|debug| debug.browser);
    let (package, serves) = task.served_package();
    if !asked.unwrap_or(serves) {
        return None;
    }
    browser::page(task, &package)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_run_in_one_process_without_a_limit() {
        for (runner, command, at, args) in [
            (
                TestRunner::Vitest,
                "vitest src/a.test.ts",
                1,
                "vitest --run --no-file-parallelism --testTimeout=0 --hookTimeout=0 src/a.test.ts",
            ),
            (
                TestRunner::Vitest,
                "test -- run --testTimeout=9",
                2,
                "test -- --no-file-parallelism --hookTimeout=0 run --testTimeout=9",
            ),
            (
                TestRunner::Jest,
                "jest",
                1,
                "jest --runInBand --testTimeout=2147483647",
            ),
            (
                TestRunner::Jest,
                "jest -i --testTimeout 5",
                1,
                "jest -i --testTimeout 5",
            ),
            (TestRunner::Node, "--test", 1, "--test"),
        ] {
            let words = command.split(' ').map(String::from).collect();
            let made = command_args(words, Some((runner, at)));
            assert_eq!(made.join(" "), args, "{command}");
        }
        let plain = vec!["server.js".to_string()];
        assert_eq!(command_args(plain.clone(), None), plain);
    }
}
