//! Right floating/docked Inspector for Automations (ADR-045, Part 3a).
//!
//! Displays either:
//! - Selected node inspector with two tabs: **Settings** (per-node parameters, clickable
//!   `{{variable}}` insertion chips, and the "With approval ↔ Full autonomy" trust toggle gated by
//!   the safety confirmation dialog) and **Data** (real in-memory Input/Output JSON from the
//!   highlighted run or last Dry Run).
//! - Flow settings panel (flow name, scope, inline Dry Run sample input + report, Delete flow).

/// The structs, one per file.
mod structs {
    pub(super) mod agent_choices;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_choices;
    pub(super) mod fields;
    mod flows_view;
    pub(super) mod variables;
}

use implementations::fields::{
    chip_button, insp_field, insp_section, json_box, readonly_kv, render_param_field,
};
use implementations::variables::{
    extract_template_vars, flow_field_hints, flow_template_vars, render_copyable_var_chips,
    truncate_json_display,
};
pub(in crate::flows::ui) use structs::agent_choices::AgentChoices;
