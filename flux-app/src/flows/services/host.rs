//! Host service adapters bridging `flux-flow` ports to `flux-app` (ADR-045, Part 2).
//!
//! Deadlock-avoidance contract:
//! - Read-only providers (`AgentDirectory`, `LimitsProvider`, `RegionProvider`, `PowerProvider`,
//!   `PluginToolCaller::is_write_tool`) read short-lived in-memory mirrors or thread-safe globals
//!   and NEVER synchronously round-trip to the GPUI thread.
//! - Fire-and-forget side effects (`cancel_run`, `close_session`, `notify`, `set_keep_awake`) push
//!   into an unbounded [`HostUiCommand`] channel pumped on the GPUI thread and return immediately.
//! - Blocking worker operations (`AgentRunner::run`, `PluginToolCaller::call_tool`) run on
//!   `flux-flow` worker threads and wait in bounded `recv_timeout` loops checking cooperative
//!   `cancel` flags and timeouts.

/// The structs, one per file.
mod structs {
    pub(super) mod flow_agent_runner;
    pub(super) mod flow_flux_ops;
    pub(super) mod flow_limits_provider;
    pub(super) mod flow_notifier;
    pub(super) mod flow_plugin_tool_caller;
    pub(super) mod flow_power_provider;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod adapters;
    pub(super) mod agent_output;
    pub(super) mod flow_agent_runner;
    mod flow_flux_ops;
    mod flow_limits_provider;
    mod flow_notifier;
    mod flow_plugin_tool_caller;
    mod flow_power_provider;
    pub(super) mod project_check;
    pub(super) mod worktrees;
}

use crate::flows::model::host::{
    FlowAgentDirectory, FlowRegionProvider, sanitize_path_segment, worktrees_root,
};
pub(in crate::flows) use crate::flows::model::host::{FlowHostMirrors, HostUiCommand};
pub(crate) use implementations::adapters::build_host_services;
use implementations::agent_output::sandbox_dir_for_flow;
use implementations::flow_agent_runner::CANCEL_POLL;
use implementations::project_check::run_project_check;
use implementations::worktrees::{
    build_cache_dir_for_worktree, is_inside_worktrees_root, is_missing_path_inside_worktrees_root,
};
use structs::flow_agent_runner::FlowAgentRunner;
use structs::flow_flux_ops::FlowFluxOps;
use structs::flow_limits_provider::FlowLimitsProvider;
use structs::flow_notifier::FlowNotifier;
use structs::flow_plugin_tool_caller::FlowPluginToolCaller;
use structs::flow_power_provider::FlowPowerProvider;
