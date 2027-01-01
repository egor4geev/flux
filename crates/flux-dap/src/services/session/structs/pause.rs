use crate::api::*;
use std::time::Instant;
pub(in crate::services::session) struct Pause {
    pub(in crate::services::session) began: Instant,
    pub(in crate::services::session) thread: Option<i64>,
    pub(in crate::services::session) stop: Stop,
    pub(in crate::services::session) all: bool,
    pub(in crate::services::session) stack_sent: bool,
    pub(in crate::services::session) reported: bool,
    pub(in crate::services::session) listed: bool,
    pub(in crate::services::session) stack: Option<DebugEvent>,
}
