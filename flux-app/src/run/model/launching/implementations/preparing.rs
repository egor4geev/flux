use std::path::Path;

use flux_run::{ConfigSource, RunConfig, RunError, RunSpec};

use crate::run::api::RunRequest;
use crate::run::model::launching::Prepared;
use crate::terminal::api::SpawnSpec;

/// What `request` starts in the project `root`. Reads its files: not for the UI thread.
pub(crate) fn prepare(request: &RunRequest, root: &Path) -> Result<Prepared, RunError> {
    let config = if request.by.agent().is_some() {
        request.config.clone()
    } else {
        current(&request.config, root)
    };
    if let Some(mut launch) = flux_run::test_launch(&config, root)? {
        match request.only.is_empty() {
            true => launch.tests = request.asked.iter().cloned().collect(),
            false => {
                launch = launch
                    .only(&request.only)
                    .ok_or(RunError::TestsNotSelectable)?;
            }
        }
        return Ok(Prepared::Tests(launch));
    }
    if !request.only.is_empty() {
        return Err(RunError::TestsNotSelectable);
    }
    let spec = flux_run::resolve_spec(&config, root)?;
    let before = match &spec.pre_launch {
        Some((program, args)) => Some(terminal(&spec, program, args)?),
        None => None,
    };
    let main = terminal(&spec, &spec.program, &spec.args)?;
    Ok(Prepared::Program { before, main })
}

/// The configuration as the project has it now: it may have been changed since the window read it,
/// by hand in the same moment too.
fn current(config: &RunConfig, root: &Path) -> RunConfig {
    let saved = match config.source {
        ConfigSource::Project => {
            flux_run::load_project_file(root)
                .unwrap_or_default()
                .configs
        }
        ConfigSource::Auto => Vec::new(),
    };
    let same = |saved: &RunConfig| saved.id == config.id && saved.name == config.name;
    saved
        .into_iter()
        .find(same)
        .unwrap_or_else(|| config.clone())
}

/// `program` in a terminal of the run panel.
fn terminal(spec: &RunSpec, program: &str, args: &[String]) -> Result<SpawnSpec, RunError> {
    Ok(SpawnSpec {
        command: Some(flux_run::terminal_command(program, args, &spec.cwd)?),
        cwd: Some(spec.cwd.clone()),
        env: spec.env.clone(),
        keep_on_exit: true,
        hosted: true,
        ..SpawnSpec::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_run::{RunConfig, TestId};

    #[test]
    fn tests_are_read_and_programs_get_a_terminal() {
        let root = std::env::temp_dir();
        let mut config = RunConfig::new_project("proj-1", "Run");
        config.command = "cargo test".into();
        let mut request = RunRequest::configuration(config);
        request.asked = Some(TestId::new("src/lib.rs", ["reads"]));
        match prepare(&request, &root) {
            Ok(Prepared::Tests(launch)) => assert_eq!(launch.tests.len(), 1),
            other => panic!("{other:?}"),
        }
        request.config.command = "cargo run".into();
        request.config.pre_launch = Some("cargo build".into());
        match prepare(&request, &root) {
            Ok(Prepared::Program { before, main }) => {
                assert!(main.hosted && main.keep_on_exit && main.command.is_some());
                assert!(before.is_some_and(|before| before.hosted));
            }
            other => panic!("{other:?}"),
        }
        request.config.command = " ".into();
        assert!(matches!(
            prepare(&request, &root),
            Err(RunError::EmptyCommand)
        ));
    }

    fn tests(request: &RunRequest, root: &Path) -> flux_run::TestLaunch {
        match prepare(request, root) {
            Ok(Prepared::Tests(launch)) => launch,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_configuration_runs_the_way_it_is_saved_now() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = "cargo test".into();
        let request = RunRequest::configuration(config.clone());
        assert_eq!(tests(&request, dir.path()).command, "cargo test");
        config.command = "cargo test --release".into();
        flux_run::save_project_file(dir.path(), &[config.clone()]).unwrap();
        assert_eq!(tests(&request, dir.path()).command, "cargo test --release");
        // Another configuration in its place is another one.
        config.name = "Release tests".into();
        flux_run::save_project_file(dir.path(), &[config]).unwrap();
        assert_eq!(tests(&request, dir.path()).command, "cargo test");
    }

    #[test]
    fn the_failed_tests_go_alone() {
        let root = std::env::temp_dir();
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = "cargo test".into();
        let failed = vec![TestId::new("src/lib.rs", ["reads"])];
        let request = RunRequest::configuration(config).with_only(failed.clone());
        let launch = tests(&request, &root);
        assert_eq!(launch.tests, failed);
        assert_eq!(launch.spec.args.last().map(String::as_str), Some("reads"));
    }
}
