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

/// The enums, one per file.
mod enums {
    pub(super) mod host_ui_command;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_mirror;
    pub(super) mod flow_agent_directory;
    pub(super) mod flow_agent_runner;
    pub(super) mod flow_flux_ops;
    pub(super) mod flow_host_mirrors;
    pub(super) mod flow_limits_provider;
    pub(super) mod flow_notifier;
    pub(super) mod flow_plugin_tool_caller;
    pub(super) mod flow_power_provider;
    pub(super) mod flow_region_provider;
    pub(super) mod mirror_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod adapters;
    pub(super) mod agent_output;
    mod flow_agent_directory;
    pub(super) mod flow_agent_runner;
    mod flow_flux_ops;
    mod flow_host_mirrors;
    mod flow_limits_provider;
    mod flow_notifier;
    mod flow_plugin_tool_caller;
    mod flow_power_provider;
    mod flow_region_provider;
    pub(super) mod project_check;
    pub(super) mod worktrees;
}

pub(crate) use enums::host_ui_command::HostUiCommand;
pub(crate) use implementations::adapters::build_host_services;
pub(crate) use implementations::agent_output::{
    build_agent_prompt, parse_agent_output, sandbox_dir_for_flow,
};
use implementations::flow_agent_runner::CANCEL_POLL;
use implementations::project_check::run_project_check;
pub(crate) use implementations::worktrees::{
    build_cache_dir_for_worktree, is_inside_worktrees_root, worktrees_root,
};
use implementations::worktrees::{is_missing_path_inside_worktrees_root, sanitize_path_segment};
pub(crate) use structs::agent_mirror::AgentMirror;
use structs::flow_agent_directory::FlowAgentDirectory;
use structs::flow_agent_runner::FlowAgentRunner;
use structs::flow_flux_ops::FlowFluxOps;
pub(crate) use structs::flow_host_mirrors::FlowHostMirrors;
use structs::flow_limits_provider::FlowLimitsProvider;
use structs::flow_notifier::FlowNotifier;
use structs::flow_plugin_tool_caller::FlowPluginToolCaller;
use structs::flow_power_provider::FlowPowerProvider;
use structs::flow_region_provider::FlowRegionProvider;
use structs::mirror_state::MirrorState;
