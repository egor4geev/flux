//! Graph edits, condition and parameter conversion, settings, labels and panel sizing for the editor.

/// The enums, one per file.
mod enums {
    pub(super) mod condition_op_choice;
}
/// The structs, one per file.
mod structs {
    pub(super) mod panel_layout;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod condition_op_choice;
    pub(super) mod conditions;
    pub(super) mod graph_edits;
    pub(super) mod labels;
    pub(super) mod panel_layout;
    pub(super) mod parameters;
    pub(super) mod settings;
}

pub(crate) use enums::condition_op_choice::ConditionOpChoice;
pub(crate) use implementations::conditions::{
    build_leaf_condition, parse_leaf_conditions, parse_single_leaf_condition,
};
pub(crate) use implementations::graph_edits::{
    apply_undo_security_invariants, non_overlapping_spawn_position, reconcile_agent_branch_edges,
};
#[cfg(feature = "scenario")]
pub use implementations::labels::now_unix_secs;
pub(crate) use implementations::labels::{
    format_duration_ms, plugin_short_name, port_label, port_label_for_node, run_status_label,
    trigger_label,
};
pub(crate) use implementations::panel_layout::pulse_height;
pub(crate) use implementations::parameters::{format_param_value, parse_param_value};
pub(crate) use implementations::settings::{
    apply_reserve_override, has_invalid_quiet_hours, parse_quiet_hours, split_csv,
};
pub(crate) use structs::panel_layout::PanelLayout;
