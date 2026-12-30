use std::path::Path;

use crate::api::{RunConfig, RunError, TestId, TestLaunch, TestRunner};
use crate::model::command::resolve_spec;
use crate::model::launch::implementations::cargo;

/// How to run the tests of `config` with their results; none when its command is no runner Flux
/// reads: it runs as any other command. Reads the project's manifests: not for the UI thread.
pub fn test_launch(config: &RunConfig, root: &Path) -> Result<Option<TestLaunch>, RunError> {
    let spec = resolve_spec(config, root)?;
    let Some((runner, spec)) = cargo::recognize(spec) else {
        return Ok(None);
    };
    Ok(Some(TestLaunch {
        runner,
        root: root.to_path_buf(),
        spec,
        command: config.display_command(),
        report: None,
        tests: Vec::new(),
    }))
}

impl TestLaunch {
    /// The same command for `tests` only (those that failed).
    pub fn only(&self, tests: &[TestId]) -> Self {
        let mut launch = self.clone();
        launch.tests = tests.to_vec();
        match self.runner {
            TestRunner::Cargo => cargo::ask_for(&mut launch.spec, tests),
            TestRunner::Go
            | TestRunner::Node
            | TestRunner::Vitest
            | TestRunner::Jest
            | TestRunner::Pytest => {}
        }
        launch
    }
}
