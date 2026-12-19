use std::sync::Arc;

/// The group being gathered: its first and past-the-last entries, how many it shows, whose
/// steps they are (a plugin's, or Claude's own).
pub(in crate::agents::model::transcript) struct Open {
    pub(in crate::agents::model::transcript) start: usize,
    pub(in crate::agents::model::transcript) end: usize,
    pub(in crate::agents::model::transcript) shown: usize,
    pub(in crate::agents::model::transcript) owner: Option<Arc<str>>,
}
