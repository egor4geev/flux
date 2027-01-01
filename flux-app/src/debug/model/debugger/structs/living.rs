use std::collections::HashMap;

/// The sessions whose adapters may still be there, those whose windows are gone among them.
#[derive(Default)]
pub(in crate::debug::model::debugger) struct Living {
    pub(in crate::debug::model::debugger) next: u64,
    pub(in crate::debug::model::debugger) killers: HashMap<u64, Box<dyn FnOnce()>>,
}
