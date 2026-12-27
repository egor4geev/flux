use std::collections::BTreeSet;

/// Owned by one document instance. Never shared with other boards or persisted with HTML.
#[derive(Default)]
pub struct BoardAccess {
    pub(in crate::model) allowed: BTreeSet<String>,
    pub(in crate::model) pending: Option<(u64, String)>,
}
