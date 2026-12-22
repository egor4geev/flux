use std::time::Instant;

use crate::model::session::Activity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Draft tab before the first message: no backend process or saved conversation yet.
    Draft,
    /// The backend process is starting.
    Starting,
    /// Idle: waiting for the user's next message.
    Idle,
    Working {
        since: Instant,
        activity: Activity,
    },
    /// Blocked on a pending user decision (permission, edit, question, plan approval).
    WaitingForUser,
    /// The backend process exited; sending a message resumes the conversation.
    Exited {
        code: Option<i32>,
    },
}
