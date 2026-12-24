use flux_agent::UserInput;

/// A message the field took out of the queue: it waits for the agent to let it go.
pub(in crate::ui::composer) struct Taken {
    pub(in crate::ui::composer) uuid: String,
    pub(in crate::ui::composer) input: UserInput,
    /// To send at once; else back into the field, to change.
    pub(in crate::ui::composer) now: bool,
}
