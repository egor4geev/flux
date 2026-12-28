use std::hash::Hash;

use flux_agent::EntryId;

/// What opens and closes in the conversation. A run of steps, a line of several steps and the
/// first of those steps have the same entry id but separate disclosures.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FoldKey {
    Entry(EntryId),
    /// A run of one or more actions folded into one line.
    Group(EntryId),
    /// Several steps on one line of the timeline.
    Row(EntryId),
}
