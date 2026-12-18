use std::time::Instant;

use crate::model::factory::QueuedCommand;
use crate::translate::AcpTranslator;

pub(in crate::model::factory) struct ConnectionState {
    pub(in crate::model::factory) session_id: Option<String>,
    pub(in crate::model::factory) init_failed: bool,
    pub(in crate::model::factory) next_msg_id: u64,
    pub(in crate::model::factory) queued: Vec<QueuedCommand>,
    pub(in crate::model::factory) translator: AcpTranslator,
    pub(in crate::model::factory) last_limits_fetch: Option<Instant>,
}
