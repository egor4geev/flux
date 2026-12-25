//! The inspector in the right island: the settings of the selected block, of several blocks, of a
//! group or of the whole flow.
//!
//! A block has two tabs: «Settings», by its kind, and «Data», what it got and gave in the run shown on
//! the canvas (kept in memory only). The switch to full autonomy asks first and holds until the next
//! edit of the flow.

/// The structs, one per file.
mod structs {
    pub(super) mod agent_choices;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod action;
    mod agent;
    mod agent_choices;
    mod approval;
    mod data_tab;
    pub(super) mod fields;
    mod flow_settings;
    pub(super) mod flows_view;
    mod flux_op;
    mod guard;
    mod project_groups;
    mod router;
    mod trigger;
    pub(super) mod variables;
}

use implementations::fields::{
    append_text, insp_param, insp_toggle, insp_vars, json_box, readonly_kv,
};
pub(in crate::ui) use implementations::fields::{
    chip_button, insp_area, insp_field, insp_group, insp_hint, insp_input_row, insp_label,
    insp_options, insp_pair, insp_section, insp_title,
};
pub(in crate::ui) use implementations::flows_view::{half_segment, head_text, plain_tile};
use implementations::variables::{
    extract_template_vars, flow_field_hints, flow_template_vars, truncate_json_display,
};
pub(in crate::ui) use structs::agent_choices::AgentChoices;
