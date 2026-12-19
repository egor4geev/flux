//! Full-bleed visual Automations workspace on GPUI (ADR-045, Parts 3a & 3b — Viewing & Editing).
//!
//! Composition matching the approved design spec (`zen-studio.html`, `Design System.md`):
//! - Full-bleed interactive node canvas (`canvas_view.rs`, `geometry.rs`) with pan/zoom/pinch,
//!   node dragging, port-to-port wire drawing with cycle protection, mid-wire `+` insert and `×`
//!   disconnect on hover, and auto-layout ("Align").
//! - Unified block catalog (`catalog.rs`) powering drag-and-drop / click-to-add from the left
//!   sidebar "Blocks" tab and the centered `+ Block` / mid-wire `+` block picker modal.
//! - Right slide-in Inspector (`inspector.rs`) bound strictly to the selected node with full
//!   editors for Fast AI Router branches, Quiet Hours & `Guard.condition` rules, `FluxOp::Notify`,
//!   plugin tool/trigger JSON-schema parameters, live Data (I/O), and Duplicate / Delete actions.
//! - Per-flow Undo/Redo (`⌘Z` / `⇧⌘Z`), grounded bottom Pulse ("Пульт"), and floating dock.

/// The enums, one per file.
mod enums {
    pub(super) mod canvas_interaction;
    pub(super) mod condition_combinator;
    pub(super) mod condition_op_choice;
    pub(super) mod inspector_tab;
    pub(super) mod left_tab;
    pub(super) mod pause_policy_choice;
    pub(super) mod pulse_right_view;
    pub(super) mod pulse_tab;
}
/// The structs, one per file.
mod structs {
    pub(super) mod canvas_notice;
    pub(super) mod catalog_cache_entry;
    pub(super) mod catalog_drag;
    pub(super) mod condition_rule_editor;
    pub(super) mod flows_view;
    pub(super) mod node_drag;
    pub(super) mod node_trace_badge;
    pub(super) mod overlay_metrics;
    pub(super) mod pan_drag;
    pub(super) mod panel_glide;
    pub(super) mod param_editor_field;
    pub(super) mod resolved_trace;
    pub(super) mod undo_history;
    pub(super) mod wire_draw;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod bindings;
    mod condition_op_choice;
    pub(super) mod conditions;
    mod flows_view;
    pub(super) mod graph_edits;
    pub(super) mod labels;
    pub(super) mod overlay_layout;
    mod overlay_metrics;
    mod panel_glide;
    pub(super) mod parameters;
    mod pause_policy_choice;
    pub(super) mod settings;
    mod undo_history;
}

pub(in crate::flows::ui) use enums::canvas_interaction::CanvasInteraction;
pub(in crate::flows::ui) use enums::condition_combinator::ConditionCombinator;
pub(in crate::flows::ui) use enums::condition_op_choice::ConditionOpChoice;
pub(in crate::flows::ui) use enums::inspector_tab::InspectorTab;
pub(in crate::flows::ui) use enums::left_tab::LeftTab;
pub(in crate::flows::ui) use enums::pause_policy_choice::PausePolicyChoice;
pub(in crate::flows::ui) use enums::pulse_right_view::PulseRightView;
pub(in crate::flows::ui) use enums::pulse_tab::PulseTab;
pub use implementations::bindings::init;
pub(crate) use implementations::bindings::{
    Cancel, DeleteSelected, DuplicateSelected, Open, PickerConfirm, PickerDown, PickerUp, Redo,
    Toggle, Undo,
};
use implementations::conditions::{
    build_condition_from_editors, parse_leaf_conditions, parse_single_leaf_condition,
};
use implementations::graph_edits::{
    apply_undo_security_invariants, non_overlapping_spawn_position, reconcile_agent_branch_edges,
};
#[cfg(feature = "scenario")]
pub(crate) use implementations::labels::now_unix_secs;
pub(in crate::flows::ui) use implementations::labels::{
    format_duration_ms, plugin_short_name, port_label, port_label_for_node, run_status_label,
    trigger_label,
};
pub(in crate::flows::ui) use implementations::overlay_layout::builder_panel_width;
pub(in crate::flows::ui) use implementations::parameters::{
    collect_params_json, format_param_value,
};
pub(in crate::flows::ui) use implementations::settings::has_invalid_quiet_hours;
use implementations::settings::{apply_reserve_override, parse_quiet_hours, split_csv};
use structs::canvas_notice::CanvasNotice;
use structs::catalog_cache_entry::CatalogCacheEntry;
pub(in crate::flows::ui) use structs::catalog_drag::CatalogDrag;
pub(in crate::flows::ui) use structs::condition_rule_editor::ConditionRuleEditor;
pub use structs::flows_view::FlowsView;
pub(in crate::flows::ui) use structs::node_drag::NodeDrag;
pub(in crate::flows::ui) use structs::node_trace_badge::NodeTraceBadge;
pub(in crate::flows::ui) use structs::overlay_metrics::OverlayMetrics;
pub(in crate::flows::ui) use structs::pan_drag::PanDrag;
use structs::panel_glide::PanelGlide;
pub(in crate::flows::ui) use structs::param_editor_field::ParamEditorField;
pub(in crate::flows::ui) use structs::resolved_trace::ResolvedTrace;
pub(in crate::flows::ui) use structs::undo_history::UndoHistory;
pub(in crate::flows::ui) use structs::wire_draw::WireDraw;
