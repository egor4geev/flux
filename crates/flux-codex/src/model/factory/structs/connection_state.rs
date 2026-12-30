use std::time::Instant;

use crate::model::factory::{QueuedCommand, SessionPolicy};
use crate::translate::CodexTranslator;

pub(in crate::model::factory) struct ConnectionState {
    pub(in crate::model::factory) thread_id: Option<String>,
    pub(in crate::model::factory) init_failed: bool,
    pub(in crate::model::factory) next_msg_id: u64,
    pub(in crate::model::factory) queued: Vec<QueuedCommand>,
    /// [`flux_agent::SessionStartOptions::may_be_unsaved`].
    pub(in crate::model::factory) may_be_unsaved: bool,
    pub(in crate::model::factory) active_model: Option<String>,
    pub(in crate::model::factory) active_effort: Option<String>,
    pub(in crate::model::factory) active_mode: String,
    pub(in crate::model::factory) policy: SessionPolicy,
    pub(in crate::model::factory) translator: CodexTranslator,
    pub(in crate::model::factory) last_limits_fetch: Option<Instant>,
    /// The chat has a name (Codex's, the user's, or the first prompt's): the next prompt doesn't
    /// name it again.
    pub(in crate::model::factory) titled: bool,
}
