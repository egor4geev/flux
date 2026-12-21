/// What a step of an Agent block starts with on its agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StepModel {
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The model has no effort levels: no effort is passed, not even the settings' one.
    pub no_efforts: bool,
}
