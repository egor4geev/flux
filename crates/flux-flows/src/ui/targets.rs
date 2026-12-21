//! Automations bound to a plugin's targets (plugin API 0.9): the «Chat» pickers of the Inspector.
//!
//! A plugin trigger with a `target-field` binds chosen targets by `settings.filter[<field>]` (an
//! array of ids; no key — every target available to agents). An action block whose tool has a
//! `target-arg` takes one picked target (a literal id) or «From trigger»
//! (`{{trigger.<field>}}`). The targets come from the plugin ([`FlowsModel::plugin_targets`]);
//! a private one (a FluxGram hidden chat) is offered only while the plugin shows it, so its id is
//! remembered in `Flow::private_targets` and shown as «Hidden chat» when the plugin no longer
//! lists it. A hidden chat's real title is never written into the flow.
//!
//! [`FlowsModel::plugin_targets`]: crate::service::FlowsModel::plugin_targets

/// The structs, one per file.
mod structs {
    pub(super) mod target_picker;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod controls;
    mod flows_view;
}

pub(in crate::ui) use crate::model::targets::node_target_chip;
use implementations::controls::{
    choose_button, hidden_hint, label_text, target_chip, target_section,
};
pub(in crate::ui) use structs::target_picker::TargetPicker;
