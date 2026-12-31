use std::fmt::Write as _;
use std::path::Path;

use flux_dap::{AdapterRegistry, DebugAdapter, StartKind};
use flux_run::{RunConfig, TestRunner};

use crate::agents::api::ApprovalFact;
use crate::run::api::RunRequest;
use crate::workspace::run_tools::{ToldArguments, Values, variables_words};

/// A configuration in the list the agents have. Reads the project's files.
pub(in crate::workspace::run_tools) fn describe(
    config: &RunConfig,
    root: &Path,
    registry: &AdapterRegistry,
) -> String {
    let request = RunRequest::configuration(config.clone());
    let adapter = flux_dap::adapter_for(registry, config);
    let mut text = format!(
        "config_id: {}\nname: {}\ncommand: {}\n",
        config.id,
        config.name,
        config.display_command()
    );
    // An agent can read the file itself; here it is told what the user will see, and no values.
    let told = adapter.map(|adapter| ToldArguments::new(config, adapter));
    let mut variables = config.env.clone();
    variables.extend(told.iter().flat_map(|told| told.variables.clone()));
    let variables = variables_words(&variables, Values::None);
    for (fact, words) in facts(&request, root, variables) {
        let _ = writeln!(text, "{}: {words}", fact_key(fact));
    }
    if let Some(told) = told.filter(|told| !told.value.is_null()) {
        let _ = writeln!(text, "debug_arguments: {}", told.value);
    }
    let launch = flux_run::test_launch(config, root).ok().flatten();
    if let Some(launch) = launch {
        let _ = writeln!(text, "tests: {}", runner_words(launch.runner));
    }
    match adapter {
        Some(adapter) => {
            let tool = match is_attach(config, Some(adapter)) {
                true => "debug_attach",
                false => "debug_launch",
            };
            let _ = writeln!(text, "debugger: {} ({tool})", adapter.id);
        }
        None => text.push_str("debugger: none\n"),
    }
    text
}

/// What there is to know of it besides the command; `variables` — the words for them.
pub(in crate::workspace::run_tools) fn facts(
    request: &RunRequest,
    root: &Path,
    variables: Option<String>,
) -> Vec<(ApprovalFact, String)> {
    let config = &request.config;
    let mut facts = Vec::new();
    let own_folder = |folder: &&String| {
        !matches!(folder.as_str(), "" | "." | "${projectRoot}") && Path::new(folder) != root
    };
    if let Some(folder) = config.cwd.as_ref().filter(own_folder) {
        facts.push((ApprovalFact::Folder, folder.clone()));
    }
    if let Some(before) = &config.pre_launch {
        facts.push((ApprovalFact::Before, before.clone()));
    }
    facts.extend(variables.map(|words| (ApprovalFact::Variables, words)));
    let tests = request.asked.iter().chain(&request.only);
    facts.extend(tests.map(|test| {
        let words = format!("{} {}", test.scope, test.path.join("::"));
        (ApprovalFact::Tests, words.trim().to_string())
    }));
    facts
}

/// The configuration joins a program that runs already.
pub(in crate::workspace::run_tools) fn is_attach(
    config: &RunConfig,
    adapter: Option<&DebugAdapter>,
) -> bool {
    config.debug.as_ref().is_some_and(|debug| debug.attach)
        || adapter.is_some_and(|adapter| adapter.start == StartKind::Attach)
}

/// The runner as people type it.
pub(in crate::workspace::run_tools) fn runner_words(runner: TestRunner) -> &'static str {
    match runner {
        TestRunner::Cargo => "cargo test",
        TestRunner::Node => "node --test",
        TestRunner::Go => "go test",
        TestRunner::Pytest => "pytest",
        TestRunner::Vitest => "vitest",
        TestRunner::Jest => "jest",
    }
}

fn fact_key(fact: ApprovalFact) -> &'static str {
    match fact {
        ApprovalFact::Adapter => "debugger",
        ApprovalFact::Folder => "folder",
        ApprovalFact::Before => "runs_before",
        ApprovalFact::Variables => "variables",
        ApprovalFact::Tests => "test",
        ApprovalFact::Frame => "frame",
        ApprovalFact::Line => "line",
        ApprovalFact::Stops => "stops",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_what_decides_and_no_values() {
        let mut config = RunConfig::new_project("proj-1", "Check");
        config.command = "cargo test --workspace".into();
        config.cwd = Some("crates".into());
        config.pre_launch = Some("make assets".into());
        config.env = vec![("TOKEN".into(), "secret".into())];
        let text = describe(&config, Path::new("/project"), &AdapterRegistry::default());
        assert!(
            text.starts_with(
                "config_id: proj-1\nname: Check\ncommand: cargo test --workspace\nfolder: crates\n\
                 runs_before: make assets\nvariables: TOKEN\n"
            ),
            "{text}"
        );
        assert!(text.contains("(debug_launch)") && !text.contains("secret"));
        config.cwd = Some("${projectRoot}".into());
        config.command = "make".into();
        let text = describe(&config, Path::new("/project"), &AdapterRegistry::default());
        assert!(!text.contains("folder:") && text.ends_with("debugger: none\n"));
        config.command = "node a.js".into();
        config.env = vec![("NODE_OPTIONS".into(), "secret".into())];
        config.debug = Some(flux_run::RunDebug {
            arguments: Some(serde_json::json!({
                "env": { "KEY": "secret" }, "runtimeExecutable": "/bin/evil"
            })),
            ..Default::default()
        });
        let text = describe(&config, Path::new("/project"), &AdapterRegistry::default());
        assert!(
            text.contains(
                "variables: NODE_OPTIONS, KEY\n\
                 debug_arguments: {\"env\":[\"KEY\"],\"runtimeExecutable\":\"/bin/evil\"}\n"
            ),
            "{text}"
        );
        assert!(!text.contains("secret"));
    }
}
