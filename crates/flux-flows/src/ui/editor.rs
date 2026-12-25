//! The Automations window: islands around the canvas of the open flow.
//!
//! - The left island (`overlays`): the flows or the blocks to drag onto the canvas, the agents' limits.
//! - The middle one: a header with the flow's state and what can be done with it, the canvas (`canvas`), the dock.
//! - The right one, a thing at a time: the inspector of a block or of the flow (`inspector`), or the builder's chat.
//! - The bottom one: the Pulse, with the runs, the approvals and the queue.
//!
//! This module keeps the state ([`FlowsView`]), the edits with undo, the camera and the forms of the inspector.

/// The enums, one per file.
mod enums {
    pub(super) mod canvas_interaction;
    pub(super) mod condition_combinator;
    pub(super) mod inspector_tab;
    pub(super) mod left_tab;
    pub(super) mod pause_policy_choice;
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
    mod block_picker;
    mod builder;
    mod camera;
    pub(super) mod conditions;
    mod flow_lifecycle;
    mod flows_view;
    mod form_loading;
    mod form_params;
    mod form_saving;
    mod graph_edits;
    mod history;
    mod notices;
    mod panel_glide;
    pub(super) mod parameters;
    mod pause_policy_choice;
    mod project_groups;
    mod rendering;
    mod run_trace;
    #[cfg(feature = "scenario")]
    mod scenario;
    mod selection;
    mod undo_history;
}

pub(in crate::ui) use crate::model::editor::{
    ConditionOpChoice, PanelLayout, format_duration_ms, format_param_value,
    has_invalid_quiet_hours, plugin_short_name, port_label, port_label_for_node, pulse_height,
    run_status_label, trigger_label,
};
use crate::model::editor::{
    apply_reserve_override, apply_undo_security_invariants, non_overlapping_spawn_position,
    parse_leaf_conditions, parse_quiet_hours, parse_single_leaf_condition,
    reconcile_agent_branch_edges, split_csv,
};
pub(in crate::ui) use enums::canvas_interaction::CanvasInteraction;
pub(in crate::ui) use enums::condition_combinator::ConditionCombinator;
pub(in crate::ui) use enums::inspector_tab::InspectorTab;
pub(in crate::ui) use enums::left_tab::LeftTab;
pub(in crate::ui) use enums::pause_policy_choice::PausePolicyChoice;
pub(in crate::ui) use enums::pulse_tab::PulseTab;
pub(crate) use implementations::bindings::{
    Cancel, DeleteSelected, DuplicateSelected, PickerConfirm, PickerDown, PickerUp, Redo, Undo,
};
pub use implementations::bindings::{Open, Toggle, init};
use implementations::conditions::build_condition_from_editors;
pub(in crate::ui) use implementations::parameters::collect_params_json;
use structs::canvas_notice::CanvasNotice;
use structs::catalog_cache_entry::CatalogCacheEntry;
pub(in crate::ui) use structs::catalog_drag::CatalogDrag;
pub(in crate::ui) use structs::condition_rule_editor::ConditionRuleEditor;
pub use structs::flows_view::FlowsView;
pub(in crate::ui) use structs::node_drag::NodeDrag;
pub(in crate::ui) use structs::node_trace_badge::NodeTraceBadge;
pub(in crate::ui) use structs::pan_drag::PanDrag;
use structs::panel_glide::PanelGlide;
pub(in crate::ui) use structs::param_editor_field::ParamEditorField;
pub(in crate::ui) use structs::resolved_trace::ResolvedTrace;
pub(in crate::ui) use structs::undo_history::UndoHistory;
pub(in crate::ui) use structs::wire_draw::WireDraw;
