//! Where a chat's tab stood.

use crate::project::api::TabArea;

/// The place of a chat's tab among the areas: the chat itself comes back with its session, later
/// than the documents ([`crate::agents::history`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedChatPlace {
    /// The session's id.
    pub session: String,
    pub area: TabArea,
    /// It was the tab in sight in its area.
    pub shown: bool,
    /// It is pinned: first in its strip.
    pub pinned: bool,
}
