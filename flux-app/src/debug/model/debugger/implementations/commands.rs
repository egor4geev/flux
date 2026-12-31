//! What the user tells the session: to go on, to stand, to show another call, to stop at other
//! places.

use std::path::Path;
use std::time::{Duration, Instant};

use flux_dap::{
    Breakpoint, BreakpointDetails, BreakpointId, DebugCommand, DebugStatus, ExceptionFilter,
    FrameId, Step, ThreadId, VariablePath,
};
use gpui::Context;

use crate::debug::api::DebuggerEvent;
use crate::debug::model::debugger::{Debugger, Session};

/// The breakpoint of "run to the caret": the store never gives such a number.
const ONCE: BreakpointId = BreakpointId(u64::MAX);

/// An adapter that hasn't said a word about a step for so long has refused it.
const REFUSED: Duration = Duration::from_secs(2);

impl Session {
    /// The thread that can be told to go; none — nothing stands, or it was told already.
    fn to_go(&self) -> Option<ThreadId> {
        let told = self.told_to_go.is_some_and(|at| at.elapsed() < REFUSED);
        match self.stands() && !told && !self.stopping {
            true => self.state.selected_thread(),
            false => None,
        }
    }

    pub(crate) fn can_go(&self) -> bool {
        self.looks_standing() && !self.stopping
    }

    /// It was told to end.
    pub(crate) fn is_stopping(&self) -> bool {
        self.stopping
    }

    /// It runs, or was told to and hasn't begun, and can be asked to stand.
    pub(crate) fn can_pause(&self) -> bool {
        let goes = *self.status() == DebugStatus::Running || self.told_to_go.is_some();
        goes && !self.stopping && !self.state.threads().is_empty()
    }
}

impl Debugger {
    /// F9; a press that comes while the program goes is not kept for later.
    pub(crate) fn go_on(&mut self) {
        self.go(DebugCommand::Continue);
    }

    /// F8, F7, ⇧F8: held down, the key steps as fast as the adapter does.
    pub(crate) fn step(&mut self, step: Step) {
        if self.go(|thread| DebugCommand::Step(thread, step))
            && let Some(session) = &mut self.session
        {
            session.stepped = Some(Instant::now());
        }
    }

    /// Whether there was anything to go.
    fn go(&mut self, how: impl FnOnce(ThreadId) -> DebugCommand) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        let Some(thread) = session.to_go() else {
            return false;
        };
        session.told_to_go = Some(Instant::now());
        session.stepped = None;
        session.chosen = false;
        session.send(vec![how(thread)]);
        true
    }

    pub(crate) fn pause(&mut self) {
        let Some(session) = self.session.as_mut().filter(|it| it.can_pause()) else {
            return;
        };
        let selected = session.state.selected_thread();
        let first = session.state.threads().first().map(|thread| thread.id);
        if let Some(thread) = selected.or(first) {
            session.send(vec![DebugCommand::Pause(thread)]);
        }
    }

    /// Goes on up to a line; whatever stops the program first, the line is forgotten then.
    pub(crate) fn run_to(&mut self, path: &Path, line: usize) {
        let there = self.breakpoints.at(path, line);
        let there = there.is_some_and(|it| it.enabled && it.details == Default::default());
        let Some(session) = self.session.as_mut().filter(|it| it.to_go().is_some()) else {
            return;
        };
        if !there || self.breakpoints.is_muted() {
            session.once = Some(Breakpoint {
                id: ONCE,
                path: path.to_path_buf(),
                line,
                enabled: true,
                details: BreakpointDetails::default(),
            });
            self.send_breakpoints();
        }
        self.go_on();
    }

    // --- What is looked at ---

    pub(crate) fn select_frame(&mut self, frame: FrameId, cx: &mut Context<Self>) {
        self.look(|session| session.state.select_frame(frame), cx);
    }

    pub(crate) fn select_thread(&mut self, thread: ThreadId, cx: &mut Context<Self>) {
        self.look(|session| session.state.select_thread(thread), cx);
    }

    fn look(
        &mut self,
        how: impl FnOnce(&mut Session) -> Vec<DebugCommand>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session.as_mut().filter(|it| it.can_go()) else {
            return;
        };
        // The values of the call before stay until those of the new one come.
        session.hold();
        session.chosen = true;
        let commands = how(session);
        session.send(commands);
        self.after(cx);
        // The one in front was chosen: its line may be out of sight. The calls of another thread may
        // still be on their way.
        if let Some(session) = self.session.as_mut().filter(|it| it.stands())
            && std::mem::take(&mut session.chosen)
        {
            cx.emit(DebuggerEvent::Looked);
        }
    }

    /// The next calls of a thread.
    pub(crate) fn more_frames(&mut self, thread: ThreadId) {
        if let Some(session) = &mut self.session {
            let from = session.state.frames(thread).len();
            session.send(vec![DebugCommand::Frames { thread, from }]);
        }
    }

    /// Opens or closes a value, or asks for the next page of a long one.
    pub(crate) fn toggle(&mut self, path: &VariablePath, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            let commands = session.state.toggle(path);
            session.send(commands);
            cx.notify();
        }
    }

    // --- The watches ---

    pub(crate) fn watch(&mut self, expression: &str, cx: &mut Context<Self>) {
        let expression = expression.trim();
        if expression.is_empty() {
            return;
        }
        self.watches.push(expression.to_string());
        if let Some(session) = &mut self.session {
            let commands = session.state.add_watch(expression);
            session.send(commands);
        }
        self.watches_changed(cx);
    }

    /// Another expression in the place of a watch; an empty one takes it away.
    pub(crate) fn change_watch(&mut self, index: usize, to: &str, cx: &mut Context<Self>) {
        let to = to.trim();
        if to.is_empty() {
            return self.remove_watch(index, cx);
        }
        let Some(there) = self.watches.get_mut(index).filter(|it| *it != to) else {
            return;
        };
        *there = to.to_string();
        if let Some(session) = &mut self.session {
            let commands = session.state.set_watches(self.watches.clone());
            session.send(commands);
        }
        self.watches_changed(cx);
    }

    pub(crate) fn remove_watch(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.watches.len() {
            return;
        }
        self.watches.remove(index);
        if let Some(session) = &mut self.session {
            let commands = session.state.remove_watch(index);
            session.send(commands);
        }
        self.watches_changed(cx);
    }

    fn watches_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(DebuggerEvent::KeptChanged);
        cx.notify();
    }

    // --- The console ---

    /// Asks in the console, at the call in front.
    pub(crate) fn evaluate(&mut self, expression: &str, cx: &mut Context<Self>) {
        if let Some(session) = self.session.as_mut().filter(|it| !it.is_over()) {
            let commands = session.state.evaluate(expression);
            session.asked.insert(session.last_line());
            session.send(commands);
            cx.emit(DebuggerEvent::Printed);
        }
    }

    pub(crate) fn clear_console(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            session.state.clear_console();
            session.asked.clear();
            session.answered.clear();
            cx.emit(DebuggerEvent::Printed);
        }
    }

    // --- Where to stop ---

    /// The breakpoints as the program has them: where the files on the disk have their lines. `once`
    /// — the line to run to.
    pub(in crate::debug::model::debugger) fn breakpoints_now(
        &self,
        once: Option<&Breakpoint>,
    ) -> Vec<Breakpoint> {
        let mut now = self.breakpoints.active();
        for breakpoint in &mut now {
            if let Some(line) = self.on_disk.get(&breakpoint.id) {
                breakpoint.line = *line;
            }
        }
        now.extend(once.cloned());
        now
    }

    /// Tells the session of the breakpoints there are now, if it knows of others.
    pub(in crate::debug::model::debugger) fn send_breakpoints(&mut self) {
        let once = self.session.as_ref().and_then(|it| it.once.clone());
        let now = self.breakpoints_now(once.as_ref());
        if let Some(session) = self.session.as_mut().filter(|it| it.link.is_some())
            && session.breakpoints != now
        {
            session.breakpoints = now.clone();
            session.send(vec![DebugCommand::Breakpoints(now)]);
        }
    }

    /// The exceptions the adapter of the session can stop at, and whether it does.
    pub(crate) fn exceptions(&self) -> Vec<(ExceptionFilter, bool)> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        let adapter = session.adapter.as_ref();
        let chosen = adapter.and_then(|adapter| self.exceptions.get(&adapter.id));
        let filters = session.state.capabilities().exceptions.iter();
        let on = |filter: &ExceptionFilter| match chosen {
            Some(chosen) => chosen.contains(&filter.id),
            None => filter.on,
        };
        filters.map(|filter| (filter.clone(), on(filter))).collect()
    }

    pub(crate) fn stop_at_exception(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        let mut chosen: Vec<String> = (self.exceptions().into_iter())
            .filter(|(filter, on)| *on && filter.id != id)
            .map(|(filter, _)| filter.id)
            .collect();
        if on {
            chosen.push(id.to_string());
        }
        let session = self.session.as_ref();
        let Some(adapter) = session.and_then(|session| session.adapter.as_ref()) else {
            return;
        };
        self.exceptions.insert(adapter.id.clone(), chosen);
        self.send_exceptions();
        cx.emit(DebuggerEvent::KeptChanged);
        cx.notify();
    }

    /// The user's choice for the adapter; without one it does as it advises.
    pub(in crate::debug::model::debugger) fn send_exceptions(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let adapter = session.adapter.as_ref();
        if let Some(chosen) = adapter.and_then(|adapter| self.exceptions.get(&adapter.id)) {
            let chosen = chosen.clone();
            session.send(vec![DebugCommand::Exceptions(chosen)]);
        }
    }
}
