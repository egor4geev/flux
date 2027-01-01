/// Who asked a run to stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StoppedBy {
    #[default]
    Person,
    /// The agent that started it.
    Agent,
    /// Flux: the tests had their time.
    Timeout,
}
