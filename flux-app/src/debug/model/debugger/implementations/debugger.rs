use std::path::Path;

use flux_dap::{BreakpointAnswer, BreakpointId, BreakpointStore};
use gpui::{Context, EventEmitter};

use crate::debug::Debugger;
use crate::debug::api::{DebuggerEvent, SavedDebug};
use crate::debug::model::debugger::Session;

impl EventEmitter<DebuggerEvent> for Debugger {}

impl Debugger {
    /// The project of the window with what was kept about it; another project's goes.
    pub(crate) fn restore(&mut self, saved: SavedDebug, cx: &mut Context<Self>) {
        self.owners.clear();
        self.breakpoints = BreakpointStore::restore(saved.breakpoints, saved.muted);
        self.watches = saved.watches;
        self.exceptions = saved.exceptions;
        self.answers.clear();
        self.on_disk.clear();
        self.breakpoints_changed(cx);
    }

    /// What the project's state keeps: the agents' breakpoints aren't the project's.
    pub(crate) fn saved(&self) -> SavedDebug {
        SavedDebug {
            breakpoints: self
                .breakpoints
                .all()
                .iter()
                .filter(|breakpoint| !self.owners.contains_key(&breakpoint.id))
                .cloned()
                .collect(),
            muted: self.breakpoints.is_muted(),
            watches: self.watches.clone(),
            exceptions: self.exceptions.clone(),
        }
    }

    /// What is debugged, or was until its panel is closed.
    pub(crate) fn session(&self) -> Option<&Session> {
        self.session.as_ref()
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
    #[cfg(feature = "scenario")]
    pub(crate) fn answered(
        &mut self,
        id: BreakpointId,
        answer: BreakpointAnswer,
        cx: &mut Context<Self>,
    ) {
        self.answers.insert(id, answer);
        cx.notify();
    }

    #[cfg(feature = "scenario")]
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
        let before = self.breakpoints.all().to_vec();
        if how(&mut self.breakpoints) {
            // What the user has changed is theirs from now on.
            self.owners.retain(|id, _| {
                let now = self.breakpoints.get(*id);
                now.is_some_and(|breakpoint| before.contains(breakpoint))
            });
            self.send_breakpoints();
            self.breakpoints_changed(cx);
        }
    }

    /// Edits have moved the breakpoints of a file. The program was built from the file as it was: the
    /// session hears of it when the file is saved.
    pub(crate) fn lines_moved(
        &mut self,
        path: &Path,
        lines: &[(BreakpointId, usize)],
        cx: &mut Context<Self>,
    ) {
        for breakpoint in self.breakpoints.in_file(path) {
            self.on_disk.entry(breakpoint.id).or_insert(breakpoint.line);
        }
        if self.breakpoints.follow(path, lines) {
            // One that has gone with its line is gone for the program too.
            self.send_breakpoints();
            self.breakpoints_changed(cx);
        }
    }

    /// The file on the disk is what its text is now.
    pub(crate) fn file_saved(&mut self, path: &Path) {
        let there: Vec<_> = (self.breakpoints.in_file(path))
            .map(|breakpoint| breakpoint.id)
            .collect();
        self.on_disk.retain(|id, _| !there.contains(id));
        if let Some(session) = self.session.as_mut().filter(|it| it.link.is_some()) {
            session.saved.insert(path.to_path_buf());
        }
        self.send_breakpoints();
    }

    pub(super) fn breakpoints_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(DebuggerEvent::KeptChanged);
        cx.notify();
    }
}
