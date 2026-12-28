/// One item of the conversation's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Item {
    /// The entry at this index.
    Entry(usize),
    /// A run of actions in chat, or minor steps for remote work. Hidden entries are skipped.
    Group { start: usize, end: usize },
}
