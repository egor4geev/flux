use crate::git::model::stash::{StashKey, StashRowKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StashRow {
    pub key: StashKey,
    pub depth: usize,
    pub kind: StashRowKind,
    pub expanded: bool,
}
