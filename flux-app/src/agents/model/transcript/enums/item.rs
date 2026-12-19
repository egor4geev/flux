/// One item of the conversation's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Item {
    /// The entry at this index.
    Entry(usize),
    /// Claude's minor steps in a row (reads, searches, thinking, task updates…): the entries at
    /// `start..end`; hidden ones among them aren't drawn.
    Group { start: usize, end: usize },
}
