//! Target bindings, picker rows, private labels and action arguments for plugin automations.

/// The enums, one per file.
mod enums {
    pub(super) mod bound_label;
    pub(super) mod target_picker_mode;
    pub(super) mod target_row;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod arguments;
    mod bound_label;
    pub(super) mod chips;
    pub(super) mod selection;
}

pub(in crate::flows) use enums::bound_label::BoundLabel;
pub(in crate::flows) use enums::target_picker_mode::TargetPickerMode;
pub(in crate::flows) use enums::target_row::TargetRow;
pub(in crate::flows) use implementations::arguments::{action_arg, with_action_arg};
pub(in crate::flows) use implementations::chips::node_target_chip;
pub(in crate::flows) use implementations::selection::{
    bound_label, channel_for, filter_ids, from_trigger_template, picker_rows, private_ids,
    toggle_target, trigger_labels, with_filter_ids,
};
