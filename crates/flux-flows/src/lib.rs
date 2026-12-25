//! Automations (Flows, ADR-045): the background service and its host adapters, model classes, built-in templates, run
//! summaries, and the visual editor (`view/`).
//!
//! By layers: the service and the decisions without a window (`model`), the editor's views (`ui`), and the host
//! adapters with processes and disk (`services`).

/// What the automations domain exposes to the workspace: window hooks.
pub mod api;
/// The service and decisions without a window: the flows model, model classes, run summaries, templates, the AI
/// builder, the block catalog, editor logic, canvas geometry, groups, zones, host commands, mirrors, plugin targets, issues of a flow and the lines of the flows' list.
mod model {
    pub(crate) mod ai_builder;
    pub(crate) mod catalog;
    pub(crate) mod editor;
    pub(crate) mod errors;
    pub(crate) mod flow_list;
    pub(crate) mod geometry;
    pub(crate) mod groups;
    pub(crate) mod host;
    pub(crate) mod issues;
    pub(crate) mod model_classes;
    pub(crate) mod service;
    pub(crate) mod summary;
    pub(crate) mod targets;
    pub mod templates;
    pub(crate) mod zones;
}
/// Views and elements: the editor, its canvas, inspector, overlays, groups, targets, list menu and builder chat.
mod ui {
    pub(crate) mod builder_chat;
    pub(crate) mod canvas;
    pub(crate) mod editor;
    pub(crate) mod groups;
    pub(crate) mod inspector;
    pub(crate) mod list_menu;
    pub(crate) mod overlays;
    pub(crate) mod targets;
}
/// Processes and disk: the host adapters, project directories, run jobs and the scripted builder for scenarios.
mod services {
    #[cfg(feature = "scenario")]
    pub(crate) mod builder_fake;
    pub(crate) mod editor;
    pub(crate) mod host;
    pub(crate) mod runs;
}

pub(crate) use model::errors;
pub(crate) use model::model_classes as models;
pub(crate) use model::summary;
pub use model::templates;

/// The automation service at its original path.
pub mod service {
    pub(crate) use super::model::service::{
        FLOW_SESSION_ENV, LiveNodeState, digest_reason_label, find_plugin_store_for_cwd,
        open_session_tab, pause_reason_label, private_approval_title, step_session,
    };
    pub use super::model::service::{
        FlowsModel, active_runs_count, global, handle_plugin_call, has_paused_queue, init,
        is_kill_switch_active, on_power_or_thermal_changed, pending_approvals_count, register_host,
        service_started,
    };
}

/// Host state and agent messages at their original path.
pub(crate) mod host {
    pub(crate) use super::model::host::{
        AgentMirror, FlowHostMirrors, HostUiCommand, build_agent_prompt, parse_agent_output,
    };
}

/// The Automations window (⇧⌘2): the list of the flows or of the blocks on the left, the canvas with
/// its header and dock in the middle, the settings of what is selected or the builder's chat on the
/// right, the Pulse with the runs, the drafts and the queue below.
pub mod view {
    #[cfg(feature = "scenario")]
    pub use super::model::editor::now_unix_secs;
    pub(crate) use super::model::{ai_builder, catalog, geometry, zones};
    #[cfg(feature = "scenario")]
    pub(crate) use super::services::builder_fake;
    pub(crate) use super::ui::canvas as canvas_view;
    pub use super::ui::editor::{FlowsView, Open, Toggle, init};
    pub(crate) use super::ui::{builder_chat, inspector, list_menu, targets};

    /// Canvas group actions and selection data at their original path.
    pub(crate) mod groups {
        pub(crate) use super::super::model::groups::Marquee;
        pub(crate) use super::super::ui::groups::{
            CancelZoneRename, ConfirmZoneRename, GroupSelection, SelectAllNodes, Ungroup, ZoneDrag,
            ZoneResize,
        };
    }
}
