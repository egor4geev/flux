use flux_dap::{BreakpointAnswer, BreakpointId, BreakpointStore};
use gpui::{Context, EventEmitter};

use crate::debug::Debugger;
use crate::debug::api::{DebuggerEvent, SavedDebug};

impl EventEmitter<DebuggerEvent> for Debugger {}

impl Debugger {
    /// The project of the window with what was kept about it; another project's goes.
    pub(crate) fn restore(&mut self, saved: SavedDebug, cx: &mut Context<Self>) {
        self.breakpoints = BreakpointStore::restore(saved.breakpoints, saved.muted);
        self.answers.clear();
        self.breakpoints_changed(cx);
    }

    /// What the project's state keeps.
    pub(crate) fn saved(&self) -> SavedDebug {
        SavedDebug {
            breakpoints: self.breakpoints.all().to_vec(),
            muted: self.breakpoints.is_muted(),
        }
    }

    pub(crate) fn breakpoints(&self) -> &BreakpointStore {
        &self.breakpoints
    }

    #[cfg(test)]
    pub(crate) fn breakpoints_mut(&mut self) -> &mut BreakpointStore {
        &mut self.breakpoints
    }

    /// What the debugger said of a breakpoint; nothing — it wasn't asked.
    pub(crate) fn answer(&self, id: BreakpointId) -> Option<&BreakpointAnswer> {
        self.answers.get(&id)
    }

    /// The debugger said this of a breakpoint.
    #[cfg_attr(
        not(feature = "scenario"),
        expect(dead_code, reason = "the sessions will call it")
    )]
    pub(crate) fn answered(
        &mut self,
        id: BreakpointId,
        answer: BreakpointAnswer,
        cx: &mut Context<Self>,
    ) {
        self.answers.insert(id, answer);
        cx.notify();
    }

    /// The debugging is over: what was said of the breakpoints isn't true any more.
    #[cfg_attr(
        not(feature = "scenario"),
        expect(dead_code, reason = "the sessions will call it")
    )]
    pub(crate) fn forget_answers(&mut self, cx: &mut Context<Self>) {
        self.answers.clear();
        cx.notify();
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
