use crate::model::stash::{StashKey, StashRowKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StashRow {
    pub key: StashKey,
    pub kind: StashRowKind,
    /// A repository's stashes are shown.
    pub expanded: bool,
}
