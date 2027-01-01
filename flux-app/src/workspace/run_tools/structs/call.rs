use std::path::PathBuf;
use std::time::Instant;

use gpui::{EntityId, WeakEntity};
use serde_json::Value;

use crate::workspace::Workspace;

/// One call of a tool that runs or debugs, from the agent's request to the answer.
pub(in crate::workspace) struct Call {
    pub(in crate::workspace) workspace: WeakEntity<Workspace>,
    /// The chat of the agent.
    pub(in crate::workspace) caller: EntityId,
    /// The agent's own number for the call: the card and its withdrawal go by it.
    pub(in crate::workspace) request: String,
    pub(in crate::workspace) tool: String,
    pub(in crate::workspace) input: Value,
    /// The project the window had when the call came: with another one the call is over.
    pub(in crate::workspace) root: PathBuf,
    /// When it must be answered at the latest, the user's thinking included: after that the agent
    /// has given it up. None — the agent waits as long as it takes.
    pub(in crate::workspace) ends: Option<Instant>,
}
