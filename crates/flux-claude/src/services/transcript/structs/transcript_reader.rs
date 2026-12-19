use flux_agent::session::Session;

use crate::services::transcript::Turn;
use crate::translate::ClaudeTranslator;

/// Turns transcript lines into the session model, the way the live frames do.
pub(in crate::services::transcript) struct Reader {
    pub(in crate::services::transcript) session: Session,
    pub(in crate::services::transcript) translator: ClaudeTranslator,
    /// The model of the last answer.
    pub(in crate::services::transcript) model: Option<String>,
    pub(in crate::services::transcript) first_prompt: Option<String>,
    /// The turn going on: when its prompt was written, when its last line was, whether it has
    /// anything of Claude's, whether it was interrupted.
    pub(in crate::services::transcript) turn: Option<Turn>,
    /// Agent calls of the main conversation → their subagent's id.
    pub(in crate::services::transcript) agents: Vec<(String, String)>,
}
