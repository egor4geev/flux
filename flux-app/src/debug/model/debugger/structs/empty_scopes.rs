use std::collections::{HashMap, HashSet};

use flux_dap::{FrameId, VariablePath, VariablesRef};

/// The groups of variables that have turned out to have none: some debuggers name the same groups
/// at every call, whether there is anything in them or not.
#[derive(Default)]
pub(in crate::debug::model::debugger) struct EmptyScopes {
    /// The groups of the calls looked at since the program stopped.
    pub(in crate::debug::model::debugger) frames:
        HashMap<FrameId, Vec<(VariablePath, VariablesRef)>>,
    /// Those the debugger has told the variables of, and whether there were none.
    pub(in crate::debug::model::debugger) answered: HashMap<VariablesRef, bool>,
    /// Those that were empty when last asked about: until the next answer they are taken for such,
    /// for a step not to bring them for a moment.
    pub(in crate::debug::model::debugger) last: HashSet<VariablePath>,
}
