//! What a session shows: as it is while the program stands, as it was while it takes a step.

use std::borrow::Cow;
use std::path::Path;
use std::rc::Rc;

use flux_dap::{
    Console, ConsoleLine, DebugRequest, DebugState, DebugStatus, OutputKind, Place, StackFrame,
    StartKind, Stop, StopReason, VariableRow,
};

use flux_run::{RunConfig, TestId};

use crate::debug::model::console_text::Voice;
use crate::debug::model::debugger::{Pace, Session, Stack};
use crate::debug::model::states::{adapter_name, exception_words, state};

impl Session {
    pub(crate) fn request(&self) -> &DebugRequest {
        &self.request
    }

    /// It is debugging this: the same configuration and the same tests of it.
    pub(crate) fn is_of(&self, config: &RunConfig, tests: &[TestId]) -> bool {
        let debugged = &self.request;
        debugged.config.id == config.id
            && debugged.config.name == config.name
            && debugged.tests == tests
    }

    /// The debugger's own name, without the languages.
    pub(crate) fn adapter_name(&self) -> &str {
        self.adapter.as_ref().map_or("", adapter_name)
    }

    /// The program is somebody else's: Flux only came to it.
    pub(crate) fn is_attached(&self) -> bool {
        let named = self.request.config.debug.as_ref();
        let asked = named.is_some_and(|debug| debug.attach);
        let adapter = self.adapter.as_ref();
        asked || adapter.is_some_and(|adapter| adapter.start == StartKind::Attach)
    }

    pub(crate) fn state(&self) -> &DebugState {
        &self.state
    }

    pub(crate) fn status(&self) -> &DebugStatus {
        self.state.status()
    }

    pub(crate) fn pace(&self) -> Pace {
        self.pace
    }

    pub(crate) fn is_over(&self) -> bool {
        matches!(
            self.status(),
            DebugStatus::Ended { .. } | DebugStatus::Failed(_)
        )
    }

    /// The thread in front stands and its calls are known.
    pub(crate) fn stands(&self) -> bool {
        let state = &self.state;
        *state.status() == DebugStatus::Paused
            && state.selected_thread().is_some_and(|selected| {
                let mut threads = state.threads().iter();
                threads.any(|thread| thread.id == selected && thread.stop.is_some())
            })
            && state.selected_frame().is_some()
    }

    /// The program stands, as far as the screen is concerned.
    pub(crate) fn looks_standing(&self) -> bool {
        match self.pace {
            Pace::Settled => *self.status() == DebugStatus::Paused,
            Pace::Held => true,
            Pace::Pale | Pace::Gone => false,
        }
    }

    /// It has shown a place in the code at least once.
    pub(crate) fn has_stood(&self) -> bool {
        self.frame.is_some()
    }

    pub(crate) fn stack(&self) -> Cow<'_, Stack> {
        match &self.held.stack {
            Some(held) => Cow::Borrowed(held),
            None => Cow::Owned(Stack::of(&self.state)),
        }
    }

    /// The groups with their variables, without the groups that have none.
    pub(crate) fn variables(&self) -> impl Iterator<Item = &VariableRow> {
        // What is kept was looked through already.
        let held = self.held.variables.as_deref();
        let rows = held.map_or_else(|| self.state.variables(), Vec::as_slice);
        let frame = self.state.selected_frame().map(|frame| frame.id);
        rows.iter()
            .filter(move |row| held.is_some() || !self.empty_scopes.hides(frame, row))
    }

    /// The program stands where there are no variables at all.
    pub(crate) fn lacks_variables(&self) -> bool {
        if !self.looks_standing() || self.variables().next().is_some() {
            return false;
        }
        let frame = self.state.selected_frame().map(|frame| frame.id);
        self.held.variables.is_some()
            || !self.state.variables().is_empty()
            || self.empty_scopes.knows(frame)
    }

    /// Keeps on the screen what is there now.
    pub(in crate::debug::model::debugger) fn hold(&mut self) {
        if self.held.variables.is_none() {
            let variables = self.variables().cloned().collect();
            self.held.variables = Some(Rc::new(variables));
        }
        self.held.keep(&self.state);
    }

    pub(crate) fn watches(&self) -> &[VariableRow] {
        match &self.held.watches {
            Some(held) => held,
            None => self.state.watch_rows(),
        }
    }

    pub(crate) fn console(&self) -> &Console {
        self.state.console()
    }

    /// Who says a line of the console.
    pub(crate) fn voice(&self, line: &ConsoleLine) -> Voice {
        match line.kind {
            _ if self.asked.contains(&line.number) => Voice::Question,
            OutputKind::Console if self.answered.contains(&line.number) => Voice::Answer,
            OutputKind::Stderr if self.answered.contains(&line.number) => Voice::Refusal,
            _ => Voice::of(line),
        }
    }

    /// The last answer that can be looked into; nothing — the user has asked something since.
    pub(crate) fn answer_with_parts(&self) -> Option<u64> {
        let last = self.answered.iter().max()?;
        let asked = self.asked.iter().max()?;
        let has_parts = !self.state.console_rows(*last).is_empty();
        (last > asked && has_parts).then_some(*last)
    }

    /// Of all the sessions of this Flux.
    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    /// The call in front.
    pub(crate) fn frame(&self) -> Option<StackFrame> {
        match &self.held.stack {
            Some(held) => held.front().cloned(),
            None => self.state.selected_frame().cloned(),
        }
    }

    /// The line to show in the code, and whether the program itself is there and not in what it has
    /// called from there.
    pub(crate) fn execution(&self) -> Option<(Place, bool)> {
        match (self.pace, &self.held.stack) {
            (Pace::Pale | Pace::Gone, _) => None,
            (_, Some(held)) => {
                let front = held.front()?;
                let innermost = held.calls.get(&held.thread?)?.first()?;
                Some((front.place.clone()?, innermost.id == front.id))
            }
            (_, None) => {
                let (place, top) = self.state.execution()?;
                Some((place.clone(), top))
            }
        }
    }

    /// The line the program itself stands at, whichever call the user looks at: of its innermost call
    /// that has one.
    pub(crate) fn stands_in(&self) -> Option<Place> {
        let calls = match (self.pace, &self.held.stack) {
            (Pace::Pale | Pace::Gone, _) => return None,
            (_, Some(held)) => held.calls.get(&held.thread?)?.as_slice(),
            (_, None) => self.state.frames(self.state.selected_thread()?),
        };
        calls.iter().find_map(|call| call.place.clone())
    }

    /// The file on the disk isn't the one the program was built from.
    pub(crate) fn was_saved_since(&self, path: &Path) -> bool {
        self.saved.contains(path)
    }

    /// Why the thread in front stands.
    pub(crate) fn stop(&self) -> Option<Stop> {
        let (threads, front) = match &self.held.stack {
            Some(held) => (held.threads.as_slice(), held.thread),
            None => (self.state.threads(), self.state.selected_thread()),
        };
        let thread = threads.iter().find(|thread| Some(thread.id) == front)?;
        thread.stop.clone()
    }

    /// The text of the exception the program stands at.
    pub(crate) fn exception(&self) -> Option<String> {
        if !self.looks_standing() {
            return None;
        }
        let stop = (self.stop()).filter(|stop| stop.reason == StopReason::Exception)?;
        let words = exception_words(stop.text.as_deref()?);
        (!words.is_empty()).then(|| words.to_string())
    }

    /// In a word or two.
    pub(crate) fn words(&self) -> String {
        let stop = self.stop();
        match self.looks_standing() {
            true => state(&DebugStatus::Paused, stop.as_ref(), self.adapter_name()),
            false => state(self.status(), stop.as_ref(), self.adapter_name()),
        }
    }

    /// What is debugged: a test by its name, else the configuration by its.
    pub(crate) fn title(&self) -> &str {
        match self.request.tests.as_slice() {
            [test] => test.name(),
            _ => &self.request.config.name,
        }
    }
}

impl Stack {
    /// The call in front.
    pub(crate) fn front(&self) -> Option<&StackFrame> {
        let calls = self.calls.get(&self.thread?)?;
        calls.iter().find(|frame| Some(frame.id) == self.frame)
    }
}
