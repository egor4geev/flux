use flux_run::{RunConfig, RunTarget, TestId};

use crate::run::api::RunRequest;

impl RunRequest {
    pub(crate) fn configuration(config: RunConfig) -> Self {
        Self {
            config,
            from_mark: false,
            asked: None,
            only: Vec::new(),
        }
    }

    pub(crate) fn mark(target: RunTarget) -> Self {
        Self {
            config: target.config,
            from_mark: true,
            asked: target.test,
            only: Vec::new(),
        }
    }

    /// The same with these of its tests only; without any, with all of them.
    pub(in crate::run) fn with_only(&self, tests: Vec<TestId>) -> Self {
        Self {
            only: tests,
            ..self.clone()
        }
    }

    /// The test is one of those that were asked for by name.
    pub(in crate::run) fn asks_for(&self, test: &TestId) -> bool {
        match self.only.is_empty() {
            true => self.asked.iter().any(|asked| asked.contains(test)),
            false => self.only.iter().any(|only| only.contains(test)),
        }
    }

    /// The same thing to run: its tab is reused. The ids of the project's configurations go by
    /// their place in the file, so the name counts as well.
    pub(in crate::run) fn is_same(&self, other: &Self) -> bool {
        self.from_mark == other.from_mark
            && self.config.id == other.config.id
            && self.config.name == other.config.name
    }
}
