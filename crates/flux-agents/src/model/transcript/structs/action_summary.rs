/// Counts for one disclosure in the current transcript, independent of the inner row layout.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionSummary {
    pub(crate) actions: usize,
    pub(crate) files: usize,
    pub(crate) errors: usize,
    pub(crate) running: bool,
}
