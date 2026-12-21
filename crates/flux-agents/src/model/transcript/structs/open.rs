use std::sync::Arc;

/// The group being gathered: its first and past-the-last entries, how many it shows, whose
/// steps they are (a plugin's, or Claude's own).
pub(in crate::model::transcript) struct Open {
    pub(in crate::model::transcript) start: usize,
    pub(in crate::model::transcript) end: usize,
    pub(in crate::model::transcript) shown: usize,
    pub(in crate::model::transcript) owner: Option<Arc<str>>,
}
