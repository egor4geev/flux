//! What the session says, batch by batch, and what stays on the screen between two stops.

use std::time::Duration;

use flux_dap::{DebugCommand, DebugEvent, DebugStatus, StopReason};
use gpui::Context;

use crate::debug::api::DebuggerEvent;
use crate::debug::model::debugger::{Awaited, Debugger, Pace, Session};

/// A step shorter than this isn't seen: nothing turns pale.
const UNSEEN: Duration = Duration::from_millis(150);

/// After so much more it isn't a step: the program runs.
const RUNS: Duration = Duration::from_millis(850);

impl Session {
    /// Sends the commands; what they ask about the place the program stands at is awaited.
    pub(in crate::debug::model::debugger) fn send(&mut self, commands: Vec<DebugCommand>) {
        let Some(link) = &self.link else {
            return;
        };
        for command in commands {
            self.awaited.extend(Awaited::by(&command));
            link.send(command);
        }
    }

    /// Applies a batch and notes which lines of the console are answers.
    pub(super) fn apply(&mut self, events: Vec<DebugEvent>) -> Vec<DebugCommand> {
        for event in &events {
            if let DebugEvent::Evaluated { request, result } = event
                && let Some(reply) = self.evaluations.remove(request)
            {
                let _ = reply.send(result.clone());
            }
            self.empty_scopes.hear(event);
        }
        let answers = |event: &DebugEvent| matches!(event, DebugEvent::Evaluated { .. });
        if !events.iter().any(answers) {
            return self.state.apply(events);
        }
        let mut commands = Vec::new();
        for event in events {
            let answer = answers(&event);
            let before = self.last_line();
            commands.extend(self.state.apply(vec![event]));
            if answer {
                self.answered.extend(before + 1..=self.last_line());
            }
        }
        commands
    }

    /// The number of the console's last line.
    pub(in crate::debug::model::debugger) fn last_line(&self) -> u64 {
        let lines = self.state.console().lines();
        lines.back().map_or(0, |line| line.number)
    }

    /// What has come may leave the screen without calls or values for a moment.
    fn unsettles(events: &[DebugEvent]) -> bool {
        events.iter().any(|event| {
            matches!(
                event,
                DebugEvent::Status(_) | DebugEvent::Threads(_) | DebugEvent::Frames { from: 0, .. }
            )
        })
    }

    /// Lets go of what there is something newer for. Whether something is still kept.
    pub(super) fn settle(&mut self) -> bool {
        if self.is_over() || self.launched.is_none() {
            self.held = Default::default();
            self.awaited.clear();
        } else if self.stands() {
            self.held.stack = None;
            if self.awaited.is_empty() {
                self.held.let_values_go();
            }
        } else {
            self.awaited.clear();
        }
        self.held.stack.is_some() || self.held.variables.is_some()
    }

    /// It stands where the user has just made it step to. After a longer one they may be busy with
    /// something else.
    pub(super) fn is_followed(&mut self) -> bool {
        let stepped = self.stepped.take();
        stepped.is_some_and(|at| at.elapsed() < UNSEEN + RUNS)
    }

    /// How the program is shown when nothing is kept from before.
    pub(super) fn pace_without_held(&self) -> Pace {
        match self.status() {
            DebugStatus::Running if self.launched.is_some() => Pace::Gone,
            _ => Pace::Settled,
        }
    }

    /// The place shown now, if it isn't the one shown before.
    pub(super) fn new_frame(&mut self) -> bool {
        if !self.stands() {
            return false;
        }
        let frame = self.state.selected_frame().map(|frame| frame.id);
        std::mem::replace(&mut self.frame, frame) != frame
    }
}

impl Debugger {
    /// A batch of the session `number`; one that is gone is not listened to any more.
    pub(in crate::debug::model::debugger) fn take(
        &mut self,
        number: u64,
        events: Vec<DebugEvent>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session.as_mut().filter(|it| it.number == number) else {
            return;
        };
        if session.is_over() {
            return;
        }
        let only_output = events
            .iter()
            .all(|event| matches!(event, DebugEvent::Output(_)));
        if only_output {
            let commands = session.state.apply(events);
            session.send(commands);
            return cx.emit(DebuggerEvent::Printed);
        }
        let unsettles = Session::unsettles(&events);
        // The calls of the thread the user has chosen come alone.
        session.chosen &= !events
            .iter()
            .any(|event| matches!(event, DebugEvent::Status(_)));
        if unsettles {
            session.told_to_go = None;
            if session.stands() {
                session.hold();
                session.fading = None;
            }
        }
        for event in &events {
            if let Some(answered) = Awaited::answered(event) {
                session.awaited.remove(&answered);
            }
            if let DebugEvent::Breakpoint { id, answer } = event
                && session.once.as_ref().is_none_or(|once| once.id != *id)
            {
                self.answers.insert(*id, answer.clone());
            }
        }
        let able = events
            .iter()
            .any(|event| matches!(event, DebugEvent::Capabilities(_)));
        let commands = session.apply(events);
        session.send(commands);
        if able {
            self.send_exceptions();
        }
        self.note_launch(cx);
        self.after(cx);
    }

    /// Brings the screen up to the session after something about it has changed.
    pub(in crate::debug::model::debugger) fn after(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let held = session.settle();
        let new_frame = session.new_frame();
        if new_frame {
            session.fading = None;
        }
        match held {
            true => self.hold(cx),
            false => {
                session.pace = session.pace_without_held();
                session.fading = None;
            }
        }
        if self.session.as_ref().is_some_and(Session::is_over) {
            return self.over(cx);
        }
        if new_frame {
            self.shows_another(cx);
        }
        cx.emit(DebuggerEvent::Moved);
        cx.notify();
    }

    /// The call in front is another: the user has chosen it, or the program stands at a new place.
    fn shows_another(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        if std::mem::take(&mut session.chosen) {
            return cx.emit(DebuggerEvent::Looked);
        }
        let followed = session.is_followed();
        let reason = session.stop().map(|stop| stop.reason);
        let aside = matches!(reason, Some(StopReason::Step));
        // The line to run to counts once, whatever has stopped the program.
        if session.once.take().is_some() {
            self.send_breakpoints();
        }
        cx.emit(DebuggerEvent::Stood { aside, followed });
    }

    /// The session has ended by itself, or for the next one to begin.
    fn over(&mut self, cx: &mut Context<Self>) {
        self.keep_points_of(None, cx);
        if self.begin_again(cx) {
            cx.emit(DebuggerEvent::Moved);
            return;
        }
        if let Some(session) = &mut self.session {
            session.count();
            session.link = None;
            session.stopping = false;
        }
        self.answers.clear();
        cx.emit(DebuggerEvent::Moved);
        cx.emit(DebuggerEvent::Ended);
        cx.notify();
    }

    /// What was on the screen stays as it was for a moment, then turns pale, then goes.
    fn hold(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        if session.fading.is_some() {
            return;
        }
        session.pace = Pace::Held;
        let number = session.number;
        session.fading = Some(cx.spawn(async move |this, cx| {
            for (time, pace) in [(UNSEEN, Pace::Pale), (RUNS, Pace::Gone)] {
                cx.background_executor().timer(time).await;
                let going = this.update(cx, |this, cx| this.fade(number, pace, cx));
                if !going.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Whether there is anything left to fade.
    fn fade(&mut self, number: u64, pace: Pace, cx: &mut Context<Self>) -> bool {
        let Some(session) = self.session.as_mut().filter(|it| it.number == number) else {
            return false;
        };
        // It stands already and only its values are late: they come one by one from now on.
        let stands = session.stands();
        if stands || pace == Pace::Gone {
            session.held = Default::default();
            session.fading = None;
        }
        session.pace = match (stands, session.status()) {
            (true, _) => Pace::Settled,
            (false, DebugStatus::Paused) if pace == Pace::Gone => Pace::Settled,
            _ => pace,
        };
        cx.emit(DebuggerEvent::Moved);
        cx.notify();
        !stands && pace != Pace::Gone
    }
}
