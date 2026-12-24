use std::collections::HashSet;

/// The drafts of new chats that are open now, in any window: another new chat doesn't take them.
#[derive(Default)]
pub(crate) struct HeldDrafts {
    pub(in crate::model::drafts) ids: HashSet<String>,
    /// How many were made in this run: their ids differ.
    pub(in crate::model::drafts) made: usize,
}
