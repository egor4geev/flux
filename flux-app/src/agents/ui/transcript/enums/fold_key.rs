use std::hash::Hash;

use flux_agent::EntryId;

/// A group and its first step have the same entry ID but separate disclosures.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::agents::ui::transcript) enum FoldKey {
    Entry(EntryId),
    Group(EntryId),
}
