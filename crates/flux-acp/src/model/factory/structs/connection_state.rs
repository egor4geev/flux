use std::time::Instant;

use crate::model::factory::QueuedCommand;
use crate::translate::AcpTranslator;

pub(in crate::model::factory) struct ConnectionState {
    pub(in crate::model::factory) session_id: Option<String>,
    pub(in crate::model::factory) init_failed: bool,
    pub(in crate::model::factory) next_msg_id: u64,
    /// The handshake hands one prompt to the pipe at a time, outside the state lock.
    pub(in crate::model::factory) writing_prompt: bool,
    /// Stop was pressed meanwhile: `session/cancel` follows that prompt.
    pub(in crate::model::factory) cancel_after_write: bool,
    pub(in crate::model::factory) queued: Vec<QueuedCommand>,
    /// [`flux_agent::SessionStartOptions::may_be_unsaved`].
    pub(in crate::model::factory) may_be_unsaved: bool,
    pub(in crate::model::factory) translator: AcpTranslator,
    pub(in crate::model::factory) last_limits_fetch: Option<Instant>,
}
