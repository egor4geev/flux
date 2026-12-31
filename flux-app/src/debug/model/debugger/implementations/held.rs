use std::rc::Rc;

use flux_dap::DebugState;

use crate::debug::model::debugger::{Held, Stack};

impl Stack {
    pub(in crate::debug::model::debugger) fn of(state: &DebugState) -> Self {
        let threads = state.threads().to_vec();
        let read = threads.iter().map(|thread| thread.id);
        let calls = read.map(|id| (id, state.frames(id).to_vec()));
        Self {
            calls: calls.filter(|(_, calls)| !calls.is_empty()).collect(),
            more: (threads.iter().map(|thread| thread.id))
                .filter(|id| state.has_more_frames(*id))
                .collect(),
            thread: state.selected_thread(),
            frame: state.selected_frame().map(|frame| frame.id),
            threads,
        }
    }
}

impl Held {
    /// Keeps the calls and the watches `state` shows, unless something is kept already.
    pub(in crate::debug::model::debugger) fn keep(&mut self, state: &DebugState) {
        self.stack.get_or_insert_with(|| Rc::new(Stack::of(state)));
        self.watches
            .get_or_insert_with(|| Rc::new(state.watch_rows().to_vec()));
    }

    pub(in crate::debug::model::debugger) fn let_values_go(&mut self) {
        self.variables = None;
        self.watches = None;
    }
}
