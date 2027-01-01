use std::rc::Rc;

use flux_dap::VariableRow;

use crate::debug::model::debugger::Stack;

/// What was on the screen when the program went on: it stays there until there is something to show
/// instead, so that a quick step doesn't blink.
#[derive(Default)]
pub(in crate::debug::model::debugger) struct Held {
    pub(in crate::debug::model::debugger) stack: Option<Rc<Stack>>,
    pub(in crate::debug::model::debugger) variables: Option<Rc<Vec<VariableRow>>>,
    pub(in crate::debug::model::debugger) watches: Option<Rc<Vec<VariableRow>>>,
}
