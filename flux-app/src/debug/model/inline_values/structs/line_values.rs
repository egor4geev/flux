/// What is written after a line of code: `sum = 14, line = {…}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LineValues {
    /// From 0.
    pub(crate) line: usize,
    pub(crate) text: String,
    /// One of them isn't what it was at the stop before.
    pub(crate) changed: bool,
}
