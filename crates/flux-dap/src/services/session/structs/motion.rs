use std::time::Instant;

/// How the program goes on: told to, but not sent to the adapter yet.
pub(in crate::services::session) struct Motion {
    /// The request of the protocol: `next`.
    pub(in crate::services::session) verb: &'static str,
    /// The adapter's number of the thread.
    pub(in crate::services::session) thread: i64,
    pub(in crate::services::session) asked: Instant,
}
