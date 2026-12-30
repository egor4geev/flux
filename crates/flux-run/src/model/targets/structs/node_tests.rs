use crate::api::TestRunner;

/// What runs the tests of a JavaScript file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::model::targets) struct NodeTests {
    pub(in crate::model::targets) runner: TestRunner,
    /// Its folder from the project.
    pub(in crate::model::targets) folder: String,
    pub(in crate::model::targets) manager: &'static str,
    /// What the project's script gives `node` before `--test`: `--import tsx`.
    pub(in crate::model::targets) options: Vec<String>,
}
