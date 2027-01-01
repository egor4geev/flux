use flux_dap::Variable;

use crate::debug::model::for_agents::ValueParts;

/// What a [`ValueTree`](super::super::structs::value_tree::ValueTree) has still to do.
pub(in crate::debug::model::for_agents) enum PendingValue {
    /// To write a value down and, with some `levels` left, to look into it.
    Write {
        variable: Variable,
        parent: String,
        levels: usize,
    },
    /// To ask the debugger for the parts of a value.
    Read(ValueParts),
}
