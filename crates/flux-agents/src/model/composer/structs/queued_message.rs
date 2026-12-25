use flux_agent::UserInput;

/// A message that waits for the agent's turn to end: a row above the field.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct QueuedMessage {
    pub(crate) uuid: String,
    /// Its first words, on one line; empty — pictures only.
    pub(crate) preview: String,
    pub(crate) pictures: usize,
    /// What the session got, to send it again at once.
    pub(crate) input: UserInput,
}
