/// What runs or is debugged where something else is to start: it has to stop first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace::run_tools) struct Occupant {
    /// The run's serial number, or the debugging's.
    pub(in crate::workspace::run_tools) number: u64,
    /// What it is and whose, for the card.
    pub(in crate::workspace::run_tools) words: String,
}
