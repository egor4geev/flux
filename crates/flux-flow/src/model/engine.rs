//! Core workflow execution engine (`FlowEngine`) and zero-idle-CPU background service
//! (`FlowService`) built on standard OS threads and `futures` channels (no tokio, ADR-019 / ADR-045).

/// The enums, one per file.
mod enums {
    pub(super) mod admit_error;
    pub(super) mod pause_check;
    pub(super) mod service_command;
    pub(super) mod step_outcome;
}
/// The structs, one per file.
mod structs {
    pub(super) mod active_run_entry;
    pub(super) mod active_runs_state;
    pub(super) mod engine_config;
    pub(super) mod engine_state;
    pub(super) mod flow_engine;
    pub(super) mod flow_service;
    pub(super) mod private_agent_directory;
    pub(super) mod run_execution;
    pub(super) mod service_mailbox;
    pub(super) mod tracked_session;
}
/// The code: the methods of the types above (named as their files), the coordinator loop, the run
/// variables, private runs, trigger matching, forced runs and the small run rules.
mod implementations {
    pub(super) mod approval_expiry;
    pub(super) mod digest_bounds;
    pub(super) mod engine_config;
    mod engine_state;
    pub(super) mod flow_engine;
    mod flow_service;
    pub(super) mod forced_runs;
    mod private_agent_directory;
    pub(super) mod private_runs;
    pub(super) mod project_resolution;
    mod run_execution;
    pub(super) mod run_variables;
    pub(super) mod service_loop;
    pub(super) mod trigger_matching;
}

pub use crate::api::{EngineSnapshot, TriggerSubscription};
use enums::admit_error::AdmitError;
use enums::pause_check::PauseCheck;
use enums::service_command::ServiceCommand;
use enums::step_outcome::StepOutcome;
use implementations::approval_expiry::approval_expiry;
use implementations::digest_bounds::push_digest_bounded;
pub use implementations::engine_config::DEFAULT_MAX_IO_HISTORY;
use implementations::forced_runs::{forced_guard, forced_router};
use implementations::private_runs::{
    is_private_approval, is_private_run, is_private_target, mask_private_steps,
    plugin_binding_target, private_summary, privatize_entry,
};
use implementations::project_resolution::resolve_flow_project;
use implementations::run_variables::{
    agent_step_sessions, initial_variables, last_session_id, set_approved_vars, set_node_output,
    set_rejected_vars, set_var,
};
use implementations::service_loop::service_loop;
use implementations::trigger_matching::{
    fallback_trigger_config, filter_names_target, matches_trigger_settings,
};
use structs::active_run_entry::ActiveRunEntry;
use structs::active_runs_state::ActiveRunsState;
pub use structs::engine_config::EngineConfig;
use structs::engine_state::EngineState;
pub use structs::flow_engine::FlowEngine;
use structs::flow_engine::WakeHook;
pub use structs::flow_service::FlowService;
use structs::private_agent_directory::PrivateAgentDirectory;
use structs::run_execution::RunExecution;
use structs::service_mailbox::ServiceMailbox;
use structs::tracked_session::TrackedSession;
