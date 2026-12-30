use flux_dap::BreakpointStore;
use gpui::{Context, EventEmitter};

use crate::debug::Debugger;
use crate::debug::api::{DebuggerEvent, SavedDebug};

impl EventEmitter<DebuggerEvent> for Debugger {}

impl Debugger {
    /// The project of the window with what was kept about it; another project's goes.
    pub(crate) fn restore(&mut self, saved: SavedDebug, cx: &mut Context<Self>) {
        self.breakpoints = BreakpointStore::restore(saved.breakpoints, saved.muted);
        self.breakpoints_changed(cx);
    }

    /// What the project's state keeps.
    pub(crate) fn saved(&self) -> SavedDebug {
        SavedDebug {
            breakpoints: self.breakpoints.all().to_vec(),
            muted: self.breakpoints.is_muted(),
        }
    }

    /// Changes the breakpoints; `how` says whether they are others now.
    pub(crate) fn change_breakpoints(
        &mut self,
        how: impl FnOnce(&mut BreakpointStore) -> bool,
        cx: &mut Context<Self>,
    ) {
        if how(&mut self.breakpoints) {
            self.breakpoints_changed(cx);
        }
    }

    fn breakpoints_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(DebuggerEvent::BreakpointsChanged);
        cx.notify();
    }
}
