use crate::model::history::SessionAge;

/// A line of the "Sessions" popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HistoryRow {
    Heading(SessionAge),
    /// A session, by its index in the list read.
    Session(usize),
}
