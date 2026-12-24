/// The first task of a new project, sent once it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FirstTask {
    /// The agent's id.
    pub(crate) agent: String,
    pub(crate) text: String,
}
