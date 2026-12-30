use flux_run::{RunConfig, RunTarget};

use crate::run::api::RunRequest;

impl RunRequest {
    pub(crate) fn configuration(config: RunConfig) -> Self {
        Self {
            config,
            from_mark: false,
            asked: None,
        }
    }

    pub(crate) fn mark(target: RunTarget) -> Self {
        Self {
            config: target.config,
            from_mark: true,
            asked: target.test,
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
