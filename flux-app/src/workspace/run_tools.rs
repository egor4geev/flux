//! Running and testing the project for the agents (their schemas are in `flux-agents`,
//! `run_specs.rs`). The run panel does it, in sight of the user; what starts something waits for
//! their word first.

use flux_agent::ToolOutput;
use gpui::{Context, EntityId, Task, Window};
use serde_json::Value;

use super::Workspace;

pub(super) fn call(
    _workspace: &mut Workspace,
    _caller: EntityId,
    _request: &str,
    tool: &str,
    _input: &Value,
    _window: &mut Window,
    _cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    Err(format!("{tool} isn't available yet."))
}
