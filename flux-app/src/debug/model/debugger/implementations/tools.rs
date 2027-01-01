//! What the agents' tools ask of the debugger besides what the user's panel does: it answers them
//! past the panel, so what is chosen and opened there stays as it is.

use flux_dap::{DebugCommand, DebugEvent, Evaluation, FrameId, ThreadId};
use futures::channel::oneshot::{self, Receiver};
use gpui::Context;
use std::path::Path;
use std::time::Duration;

use crate::debug::api::DebuggerEvent;
use crate::debug::model::debugger::{Debugger, Session};
use crate::debug::model::for_agents::is_delve_command;

/// The debugger's words for a value, or why there is none.
type Answer = Result<Evaluation, String>;

const GONE: &str = "The debugging is over.";

impl Session {
    /// Asks the debugger for what the panel isn't told of.
    pub(crate) fn inspect(&self, command: DebugCommand) -> Result<Receiver<DebugEvent>, String> {
        let link = self.link.as_ref().ok_or(GONE)?;
        Ok(link.inspect(command))
    }

    /// The innermost call where the program stands, whichever one the user looks at. None — it
    /// runs, was told to go, or its calls aren't known yet. Every stop has calls of its own.
    pub(crate) fn stands_at(&self) -> Option<FrameId> {
        if !self.stands() || self.told_to_go.is_some() {
            return None;
        }
        let calls = self.state.frames(self.state.selected_thread()?);
        calls.iter().find(|call| !call.label).map(|call| call.id)
    }

    /// The debugger would do this as a command of its own instead of evaluating it: Delve does so
    /// with everything after `dlv `, whatever it is asked for.
    pub(crate) fn takes_for_command(&self, expression: &str) -> bool {
        let is_delve = self.adapter.as_ref().is_some_and(|adapter| {
            let program = Path::new(&adapter.command).file_stem();
            adapter.id == "delve" || program.is_some_and(|program| program == "dlv")
        });
        is_delve && is_delve_command(expression)
    }

    /// How long ago it was told to go, while the debugger hasn't said a word about it.
    pub(crate) fn waits_to_go(&self) -> Option<Duration> {
        self.told_to_go.map(|at| at.elapsed())
    }

    /// The call `id`, else the innermost one; only while the program stands there.
    pub(crate) fn call_to_read(&self, id: Option<u64>) -> Result<FrameId, String> {
        let innermost = self.stands_at().ok_or(
            "The program is not paused: there is nothing to read. Use debug_continue_or_step with \
             the action wait, or pause.",
        )?;
        let Some(id) = id else {
            return Ok(innermost);
        };
        let threads = self.state.threads().iter();
        let mut calls = threads.flat_map(|thread| self.state.frames(thread.id));
        let call = calls.find(|call| !call.label && call.id.0 == id);
        call.map(|call| call.id).ok_or_else(|| {
            format!(
                "There is no call {id} at this stop: the ids change every time the program goes \
                 on. debug_get_stack_trace has the ones of now."
            )
        })
    }
}

impl Debugger {
    /// Evaluates for an agent. The expression and its value are in the console, where the user
    /// sees them.
    pub(crate) fn evaluate_for_agent(
        &mut self,
        frame: FrameId,
        expression: &str,
        cx: &mut Context<Self>,
    ) -> Result<Receiver<Answer>, String> {
        let session = self.session.as_mut().ok_or(GONE)?;
        let (request, command) = session.state.evaluate_in(frame, expression);
        let (reply, answer) = oneshot::channel();
        session.evaluations.insert(request, reply);
        session.asked.insert(session.last_line());
        session.send(vec![command]);
        cx.emit(DebuggerEvent::Printed);
        Ok(answer)
    }

    /// Asks for the calls of a thread from the one with the number `from` on.
    pub(crate) fn ask_for_calls(&self, thread: ThreadId, from: usize) {
        if let Some(link) = self.session().and_then(|session| session.link.as_ref()) {
            link.send(DebugCommand::Frames { thread, from });
        }
    }
}
