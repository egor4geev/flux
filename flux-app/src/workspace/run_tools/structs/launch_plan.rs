use flux_dap::AdapterRegistry;

use crate::agents::api::ToolApproval;
use crate::run::api::RunRequest;
use crate::workspace::run_tools::Occupant;

/// What an agent is about to start: made before the user is asked and once more after their answer.
/// It starts only if the two are the same.
#[derive(Clone, Debug)]
pub(in crate::workspace::run_tools) struct LaunchPlan {
    pub(in crate::workspace::run_tools) request: RunRequest,
    /// The debuggers the project has.
    pub(in crate::workspace::run_tools) registry: AdapterRegistry,
    /// The card without what has to stop.
    pub(in crate::workspace::run_tools) card: ToolApproval,
    /// What has to stop, unless it is the agent's own.
    pub(in crate::workspace::run_tools) stops: Option<Occupant>,
}
