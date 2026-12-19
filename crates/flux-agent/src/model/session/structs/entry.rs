use crate::model::session::EntryKind;

/// Stable identifier of an entry while the session lives (tracks per-entry UI state such as
/// expanded/collapsed or copied).
pub type EntryId = u64;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: EntryId,
    pub kind: EntryKind,
}
