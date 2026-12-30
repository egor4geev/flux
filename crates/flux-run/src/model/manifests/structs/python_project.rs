/// Where a Python file belongs and what runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::model) struct PythonProject {
    /// Its folder from the project in the window; empty — the project itself.
    pub(in crate::model) folder: String,
    /// From `folder`; or a name to be found in `PATH`.
    pub(in crate::model) interpreter: String,
}
