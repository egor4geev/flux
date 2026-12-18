//! The engine's vocabulary: the workflow graph's node configurations, trigger events, runs and
//! their traces, and the host ports.
//!
//! Host trait boundaries implemented by `flux-app` (Part 2) and by deterministic fakes in tests.
//!
//! `flux-flow` never depends on `flux-app` or `gpui`: limits (`LatestLimits`), country check
//! (`RegionGuard`), agent sessions (`ClaudeHub` / `ClaudeStore`), plugin tools (`PluginServices`),
//! and sleep/power/thermal state (`app/power.rs`) are all supplied through these traits.

/// The enums, one per file.
mod enums {
    pub(super) mod agent_selection;
    pub(super) mod approval_mode;
    pub(super) mod approval_resolution;
    pub(super) mod condition;
    pub(super) mod digest_reason;
    pub(super) mod event_scope;
    pub(super) mod event_source;
    pub(super) mod flow_scope;
    pub(super) mod flux_op_config;
    pub(super) mod ingest_outcome;
    pub(super) mod node_kind;
    pub(super) mod notification_kind;
    pub(super) mod pause_policy;
    pub(super) mod pause_reason;
    pub(super) mod plugin_tool_outcome;
    pub(super) mod region_verdict;
    pub(super) mod run_status;
    pub(super) mod sandbox_profile;
    pub(super) mod thermal_level;
    pub(super) mod trace_event;
    pub(super) mod work_kind;
    pub(super) mod zone_tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_node_config;
    pub(super) mod agent_run_request;
    pub(super) mod agent_run_result;
    pub(super) mod agent_step_session;
    pub(super) mod approval_config;
    pub(super) mod approval_summary;
    pub(super) mod digest_entry;
    pub(super) mod dry_run_options;
    pub(super) mod dry_run_report;
    pub(super) mod edge;
    pub(super) mod engine_snapshot;
    pub(super) mod flow_notification;
    pub(super) mod flux_op_request;
    pub(super) mod guard_config;
    pub(super) mod host_services;
    pub(super) mod layout_point;
    pub(super) mod media_attachment;
    pub(super) mod noop_flux_ops;
    pub(super) mod noop_notifier;
    pub(super) mod plugin_action_config;
    pub(super) mod plugin_tool_request;
    pub(super) mod power_state;
    pub(super) mod project_entry;
    pub(super) mod queued_event;
    pub(super) mod quota_router_config;
    pub(super) mod run_id;
    pub(super) mod run_io_snapshot;
    pub(super) mod run_log_entry;
    pub(super) mod step_io_record;
    pub(super) mod system_clock;
    pub(super) mod trigger_config;
    pub(super) mod trigger_event;
    pub(super) mod trigger_subscription;
    pub(super) mod zone;
}
/// The traits, one per file.
mod traits {
    pub(super) mod agent_directory;
    pub(super) mod agent_runner;
    pub(super) mod clock;
    pub(super) mod flux_ops_host;
    pub(super) mod limits_provider;
    pub(super) mod notifier;
    pub(super) mod plugin_tool_caller;
    pub(super) mod power_provider;
    pub(super) mod region_provider;
}
/// The code of the types above: one file per type, named as the type's file, and the serde
/// defaults of their fields.
mod implementations {
    pub(super) mod defaults;
    mod noop_flux_ops;
    mod noop_notifier;
    mod power_state;
    mod run_id;
    pub(super) mod run_log_entry;
    mod system_clock;
}

pub use enums::agent_selection::AgentSelection;
pub use enums::approval_mode::ApprovalMode;
pub use enums::approval_resolution::ApprovalResolution;
pub use enums::condition::Condition;
pub use enums::digest_reason::DigestReason;
pub use enums::event_scope::EventScope;
pub use enums::event_source::EventSource;
pub use enums::flow_scope::FlowScope;
pub use enums::flux_op_config::FluxOpConfig;
pub use enums::ingest_outcome::IngestOutcome;
pub use enums::node_kind::NodeKind;
pub use enums::notification_kind::NotificationKind;
pub use enums::pause_policy::PausePolicy;
pub use enums::pause_reason::PauseReason;
pub use enums::plugin_tool_outcome::PluginToolOutcome;
pub use enums::region_verdict::RegionVerdict;
pub use enums::run_status::RunStatus;
pub use enums::sandbox_profile::SandboxProfile;
pub use enums::thermal_level::ThermalLevel;
pub use enums::trace_event::TraceEvent;
pub use enums::work_kind::WorkKind;
pub use enums::zone_tone::ZoneTone;
pub use structs::agent_node_config::AgentNodeConfig;
pub use structs::agent_run_request::AgentRunRequest;
pub use structs::agent_run_result::AgentRunResult;
pub use structs::agent_step_session::AgentStepSession;
pub use structs::approval_config::ApprovalConfig;
pub use structs::approval_summary::ApprovalSummary;
pub use structs::digest_entry::DigestEntry;
pub use structs::dry_run_options::DryRunOptions;
pub use structs::dry_run_report::DryRunReport;
pub use structs::edge::Edge;
pub use structs::engine_snapshot::EngineSnapshot;
pub use structs::flow_notification::FlowNotification;
pub use structs::flux_op_request::FluxOpRequest;
pub use structs::guard_config::GuardConfig;
pub use structs::host_services::HostServices;
pub use structs::layout_point::LayoutPoint;
pub use structs::media_attachment::MediaAttachment;
pub use structs::noop_flux_ops::NoopFluxOps;
pub use structs::noop_notifier::NoopNotifier;
pub use structs::plugin_action_config::PluginActionConfig;
pub use structs::plugin_tool_request::PluginToolRequest;
pub use structs::power_state::PowerState;
pub use structs::project_entry::ProjectEntry;
pub use structs::queued_event::QueuedEvent;
pub use structs::quota_router_config::QuotaRouterConfig;
pub use structs::run_id::RunId;
pub use structs::run_io_snapshot::RunIoSnapshot;
pub use structs::run_log_entry::RunLogEntry;
pub use structs::step_io_record::StepIoRecord;
pub use structs::system_clock::SystemClock;
pub use structs::trigger_config::TriggerConfig;
pub use structs::trigger_event::TriggerEvent;
pub use structs::trigger_subscription::TriggerSubscription;
pub use structs::zone::Zone;
pub use traits::agent_directory::AgentDirectory;
pub use traits::agent_runner::AgentRunner;
pub use traits::clock::Clock;
pub use traits::flux_ops_host::FluxOpsHost;
pub use traits::limits_provider::LimitsProvider;
pub use traits::notifier::Notifier;
pub use traits::plugin_tool_caller::PluginToolCaller;
pub use traits::power_provider::PowerProvider;
pub use traits::region_provider::RegionProvider;
