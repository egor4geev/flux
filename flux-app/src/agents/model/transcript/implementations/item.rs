use flux_agent::{Entry, EntryKind};

use crate::agents::model::transcript::Item;

impl Item {
    /// The entries it shows.
    pub(in crate::agents) fn range(self) -> std::ops::Range<usize> {
        match self {
            Item::Entry(index) => index..index + 1,
            Item::Group { start, end } => start..end,
        }
    }

    /// The entry, when the item is one.
    pub(in crate::agents::model::transcript) fn kind(
        self,
        entries: &[Entry],
    ) -> Option<&EntryKind> {
        match self {
            Item::Entry(index) => entries.get(index).map(|entry| &entry.kind),
            Item::Group { .. } => None,
        }
    }
}
