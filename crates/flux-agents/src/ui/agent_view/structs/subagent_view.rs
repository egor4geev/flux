use flux_agent::EntryId;

use crate::transcript::TranscriptState;

/// One level of subagents in sight: the Agent call and its own list.
pub struct AgentView {
    pub tool: EntryId,
    pub transcript: TranscriptState,
}
