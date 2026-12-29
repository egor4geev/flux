//! App-wide background automation service and GPUI model (`FlowsModel`, ADR-045 Part 2).
//!
//! Owns the single [`FlowService`] instance, pumps live [`TraceEvent`]s and [`HostUiCommand`]s on
//! the GPUI thread, mirrors host state (`ReadyAgents`, `LatestLimits`, `RegionGuard`, `Settings`,
//! plugin manifests) without blocking background threads, synchronizes active trigger subscriptions
//! to plugins, and handles API 0.8 `automation` plugin calls.
//!
//! API 0.9 (automations bound to chats): a flow's bindings are the grants of its plugin tool calls
//! ([`flow_grants`]); a private run's approvals never reach the Pulse or remote watchers — each is
//! delivered to its plugin ([`FlowsModel::sync_private_approvals`]); a private agent step runs in a
//! fresh session that saves nothing and is shut down after it; the plugins' targets for the
//! pickers are read with [`FlowsModel::plugin_targets`], their changes bump
//! [`FlowsModel::targets_gen`].
//!
//! [`FlowService`]: flux_flow::FlowService
//! [`TraceEvent`]: flux_flow::TraceEvent
//! [`HostUiCommand`]: crate::host::HostUiCommand

/// The enums, one per file.
mod enums {
    pub(super) mod flow_mutation;
    pub(super) mod live_node_state;
    pub(super) mod notification_severity;
}
/// The structs, one per file.
mod structs {
    pub(super) mod active_agent_run;
    pub(super) mod active_node_activity;
    pub(super) mod flows_model;
    pub(super) mod global_flows;
    pub(super) mod live_flow_trace;
    pub(super) mod private_approval;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod approvals;
    mod dry_runs;
    pub(super) mod flows_model;
    mod global_flows;
    pub(super) mod host;
    pub(super) mod lifecycle;
    pub(super) mod notifications;
    pub(super) mod plugins;
    mod run_policy;
    pub(super) mod sessions;
    pub(super) mod status;
}

pub(crate) use enums::flow_mutation::FlowMutation;
pub(crate) use enums::live_node_state::LiveNodeState;
use enums::notification_severity::NotificationSeverity;
pub(crate) use implementations::approvals::private_approval_title;
pub use implementations::approvals::service_started;
use implementations::approvals::{
    flow_name_of, keep_private_targets, plugin_entry, plugin_takes_private_approvals,
    private_approval_notice, send_to_plugin, to_plugin_approval, watcher_replay_events,
};
pub(crate) use implementations::flows_model::FLOW_SESSION_ENV;
use implementations::flows_model::MAX_CACHED_RUNS;
pub use implementations::host::register_host;
use implementations::host::{
    notify_window, open_session_tab_in_window, plugin_store_for_cwd, plugin_stores,
};
pub use implementations::lifecycle::{
    active_runs_count, global, handle_plugin_call, has_paused_queue, init, is_kill_switch_active,
    on_power_or_thermal_changed, pending_approvals_count,
};
pub(crate) use implementations::notifications::{digest_reason_label, pause_reason_label};
use implementations::notifications::{localize_notification, map_notice_kind, shown_in_view};
pub(crate) use implementations::plugins::{find_plugin_store_for_cwd, flow_grants};
use implementations::plugins::{
    flow_uses_full_autonomy, plugin_has_automations_permission, sync_plugin_subscriptions,
    to_flow_event,
};
use implementations::sessions::{
    compute_session_activity, count_turn_rounds, last_exit_error, last_turn_assistant_text,
    last_turn_error,
};
pub(crate) use implementations::sessions::{open_session_tab, step_session};
use implementations::status::build_engine_status;
use structs::active_agent_run::ActiveAgentRun;
pub(crate) use structs::active_node_activity::ActiveNodeActivity;
pub use structs::flows_model::FlowsModel;
use structs::global_flows::GlobalFlows;
pub(crate) use structs::live_flow_trace::LiveFlowTrace;
use structs::private_approval::PrivateApproval;
