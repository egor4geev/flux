use flux_agent::{Entry, EntryKind};

use crate::model::transcript::Item;

impl Item {
    /// The entries it shows.
    pub(crate) fn range(self) -> std::ops::Range<usize> {
        match self {
            Item::Entry(index) => index..index + 1,
            Item::Group { start, end } => start..end,
        }
    }

    /// The entry, when the item is one.
    pub(in crate::model::transcript) fn kind(self, entries: &[Entry]) -> Option<&EntryKind> {
        match self {
            Item::Entry(index) => entries.get(index).map(|entry| &entry.kind),
            Item::Group { .. } => None,
        }
    }
}
