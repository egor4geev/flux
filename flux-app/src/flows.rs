//! Automations (Flows, ADR-045): the background service and its host adapters, model classes, built-in templates, run
//! summaries, and the visual editor (`view/`).
//!
//! By layers: the service and the decisions without a window (`model`), the editor's views (`ui`), and the host
//! adapters with processes and disk (`services`).

/// What the automations domain exposes to the workspace: window hooks.
pub(crate) mod api;
/// The service and decisions without a window: the flows model, model classes, run summaries, templates, the AI
/// builder, the block catalog, editor logic, canvas geometry, groups, zones, host commands, mirrors and plugin targets.
mod model {
    pub(crate) mod ai_builder;
    pub(crate) mod catalog;
    pub(crate) mod editor;
    pub(crate) mod geometry;
    pub(crate) mod groups;
    pub(crate) mod host;
    pub(crate) mod model_classes;
    pub(crate) mod service;
    pub(crate) mod summary;
    pub(crate) mod targets;
    pub(crate) mod templates;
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

pub(crate) use model::model_classes as models;
pub(crate) use model::{summary, templates};

/// The automation service at its original path.
pub(crate) mod service {
    pub(crate) use super::model::service::{
        FLOW_SESSION_ENV, FlowsModel, LiveNodeState, active_runs_count, digest_reason_label,
        find_plugin_store_for_cwd, global, handle_plugin_call, has_paused_queue, init,
        is_kill_switch_active, on_power_or_thermal_changed, open_session_tab, pause_reason_label,
        pending_approvals_count, private_approval_title, register_host, service_started,
        step_session,
    };
}

/// Host state and agent messages at their original path.
pub(crate) mod host {
    pub(crate) use super::model::host::{
        AgentMirror, FlowHostMirrors, HostUiCommand, build_agent_prompt, parse_agent_output,
    };
}

/// Full-bleed visual Automations workspace on GPUI (ADR-045, Parts 3a & 3b — Viewing & Editing).
///
/// Composition matching the approved design spec (`zen-studio.html`, `Design System.md`):
/// - Full-bleed interactive node canvas (`canvas_view.rs`, `geometry.rs`) with pan/zoom/pinch,
///   node dragging, port-to-port wire drawing with cycle protection, mid-wire `+` insert and `×`
///   disconnect on hover, and auto-layout ("Align").
/// - Unified block catalog (`catalog.rs`) powering drag-and-drop / click-to-add from the left
///   sidebar "Blocks" tab and the centered `+ Block` / mid-wire `+` block picker modal.
/// - Right slide-in Inspector (`inspector.rs`) bound strictly to the selected node with full
///   editors for Fast AI Router branches, Quiet Hours & `Guard.condition` rules, `FluxOp::Notify`,
///   plugin tool/trigger JSON-schema parameters, live Data (I/O), and Duplicate / Delete actions.
/// - Per-flow Undo/Redo (`⌘Z` / `⇧⌘Z`), grounded bottom Pulse ("Пульт"), and floating dock.
pub(crate) mod view {
    #[cfg(feature = "scenario")]
    pub(crate) use super::model::editor::now_unix_secs;
    pub(in crate::flows) use super::model::{ai_builder, catalog, geometry, zones};
    #[cfg(feature = "scenario")]
    pub(in crate::flows) use super::services::builder_fake;
    pub(in crate::flows) use super::ui::canvas as canvas_view;
    pub(crate) use super::ui::editor::*;
    pub(in crate::flows) use super::ui::{builder_chat, inspector, list_menu, targets};

    /// Canvas group actions and selection data at their original path.
    pub(in crate::flows) mod groups {
        pub(in crate::flows) use super::super::model::groups::Marquee;
        pub(in crate::flows) use super::super::ui::groups::{
            CancelZoneRename, ConfirmZoneRename, GroupSelection, SelectAllNodes, Ungroup, ZoneDrag,
            ZoneResize,
        };
    }
}
