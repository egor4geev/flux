use flux_agent::Status;

use crate::model::session::AgentSession;

impl AgentSession {
    /// True when a live backend connection is initialized and can answer `fetch_limits`.
    pub(crate) fn can_fetch_limits_live(&self) -> bool {
        self.connection.is_some()
            && !matches!(self.model.status, Status::Starting | Status::Exited { .. })
    }

    /// Requests fresh subscription limits over this session's live connection.
    pub(crate) fn request_live_limits(&self) -> bool {
        self.connection
            .as_ref()
            .is_some_and(|conn| conn.fetch_limits().is_ok())
    }
}
