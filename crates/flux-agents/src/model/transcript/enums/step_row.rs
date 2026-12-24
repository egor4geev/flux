/// A line of the timeline of the agent's steps: indices of the entries it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StepRow {
    /// A step of its own.
    One(usize),
    /// Reads and searches in a row: "Read 3 files · searched 2 times".
    Looks(Vec<usize>),
    /// Changes of the task list in a row.
    Tasks(Vec<usize>),
    /// The steps of one plugin in a row, with the thoughts between them.
    Plugin(Vec<usize>),
}
