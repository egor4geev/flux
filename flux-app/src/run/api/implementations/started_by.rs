use gpui::EntityId;

use crate::run::api::StartedBy;

impl StartedBy {
    /// The session whose agent did; none — a person.
    pub(crate) fn agent(self) -> Option<EntityId> {
        match self {
            Self::Person => None,
            Self::Agent(session) => Some(session),
        }
    }
}
