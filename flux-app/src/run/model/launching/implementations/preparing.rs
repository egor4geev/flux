use std::path::Path;

use flux_run::{RunError, RunSpec};

use crate::run::api::RunRequest;
use crate::run::model::launching::Prepared;
use crate::terminal::api::SpawnSpec;

/// What `request` starts in the project `root`. Reads its manifests: not for the UI thread.
pub(crate) fn prepare(request: &RunRequest, root: &Path) -> Result<Prepared, RunError> {
    if let Some(mut launch) = flux_run::test_launch(&request.config, root)? {
        launch.tests = request.asked.iter().cloned().collect();
        return Ok(Prepared::Tests(launch));
    }
    let spec = flux_run::resolve_spec(&request.config, root)?;
    let before = match &spec.pre_launch {
        Some((program, args)) => Some(terminal(&spec, program, args)?),
        None => None,
    };
    let main = terminal(&spec, &spec.program, &spec.args)?;
    Ok(Prepared::Program { before, main })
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
}
