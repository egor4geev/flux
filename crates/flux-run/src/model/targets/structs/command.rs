use crate::api::RunLanguage;

/// What runs a target.
#[derive(Clone)]
pub(in crate::model::targets) struct Command {
    pub(in crate::model::targets) language: RunLanguage,
    /// The folder to run it in, from the project; empty — the project itself.
    pub(in crate::model::targets) folder: String,
    pub(in crate::model::targets) program: String,
    pub(in crate::model::targets) args: Vec<String>,
    /// What builds it first, when the program doesn't do it itself.
    pub(in crate::model::targets) before: Option<String>,
}
