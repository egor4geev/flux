//! The end of a session: asked for, or Flux's own. The adapters are processes in groups of their own:
//! those that haven't ended by themselves when Flux quits are killed.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use flux_dap::{DebugCommand, DebugRequest};
use gpui::{App, Context, Global};

use crate::debug::api::DebuggerEvent;
use crate::debug::model::debugger::{Debugger, Living};
use crate::run::MovedConfig;
use crate::run::api::StartedBy;

/// gpui gives everything 100 ms when Flux quits (`SHUTDOWN_TIMEOUT`).
const LAST_MOMENT: Duration = Duration::from_millis(50);

/// The core ends an adapter politely, then by force, in less than this.
const POLITE_END: Duration = Duration::from_secs(6);

impl Global for Living {}

pub(super) fn next_number(cx: &mut App) -> u64 {
    if !cx.has_global::<Living>() {
        cx.set_global(Living::default());
        cx.on_app_quit(|cx| {
            let killers = std::mem::take(&mut cx.global_mut::<Living>().killers);
            let moment = cx.background_executor().timer(LAST_MOMENT);
            async move {
                if killers.is_empty() {
                    return;
                }
                moment.await;
                for kill in killers.into_values() {
                    kill();
                }
            }
        })
        .detach();
    }
    let living = cx.global_mut::<Living>();
    living.next += 1;
    living.next
}

pub(super) fn remember(number: u64, killer: Box<dyn FnOnce()>, cx: &mut App) {
    cx.global_mut::<Living>().killers.insert(number, killer);
}

/// The adapter of a session has ended.
pub(super) fn forget(number: u64, cx: &mut App) {
    cx.global_mut::<Living>().killers.remove(&number);
}

/// Until the sessions before this one have ended, or `canceled`: their programs may hold the port or
/// the file the next one needs. Called off the window's thread.
pub(super) fn wait_for(leaving: &[Arc<AtomicBool>], canceled: impl Fn() -> bool) {
    let since = Instant::now();
    let gone = || leaving.iter().all(|ended| ended.load(Ordering::Acquire));
    while !gone() && !canceled() && since.elapsed() < POLITE_END {
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Debugger {
    /// Something is debugged and hasn't ended.
    pub(crate) fn is_live(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| !session.is_over())
    }

    /// Asks what is debugged to end politely: Flux quits, and has a moment for it.
    pub(crate) fn ask_to_end(&self) {
        if let Some(link) = self.session.as_ref().and_then(|it| it.link.as_ref()) {
            link.send(DebugCommand::Stop);
        }
    }

    /// ■ : the program ends, one that was only joined goes on without Flux. The session is gone at
    /// once, its adapter ends out of sight.
    pub(crate) fn close(&mut self, cx: &mut Context<Self>) {
        if self.session.is_some() {
            self.keep_points_of(None, cx);
            self.let_go(cx);
            cx.emit(DebuggerEvent::Moved);
            cx.emit(DebuggerEvent::Closed);
            cx.notify();
        }
    }

    /// The same once more: after it has ended, if it still goes on. It is a button's: whoever
    /// started it before, a person does now.
    pub(crate) fn restart(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        let request = session.request.clone();
        match session.is_over() {
            true => cx.emit(DebuggerEvent::Again(Box::new(request), StartedBy::Person)),
            false => self.stop_and_start(request, StartedBy::Person, cx),
        }
    }

    /// The configurations were saved in their window: the one debugged is known by its new place and
    /// name. How it is started, the next start reads.
    pub(crate) fn configs_saved(&mut self, moved: &[MovedConfig], cx: &mut Context<Self>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let again = session.again.as_mut().map(|(request, _)| request.as_mut());
        for request in [Some(&mut session.request), again] {
            let Some(config) = request.map(|request| &mut request.config) else {
                continue;
            };
            let mut now = config.clone();
            MovedConfig::follow(moved, &mut now);
            (config.id, config.name, config.source) = (now.id, now.name, now.source);
        }
        cx.notify();
    }

    /// `request` begins when what is debugged now has ended. Asked again, it ends at once.
    pub(in crate::debug::model::debugger) fn stop_and_start(
        &mut self,
        request: DebugRequest,
        by: StartedBy,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.stopping = true;
        session.again = Some((Box::new(request), by));
        match &session.link {
            Some(link) => link.send(DebugCommand::Stop),
            // It hasn't begun: there is nothing to wait for.
            None => {
                self.begin_again(cx);
            }
        }
        cx.notify();
    }

    /// What was to begin after the session does; whether there was anything.
    pub(in crate::debug::model::debugger) fn begin_again(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        let again = self
            .session
            .as_mut()
            .and_then(|session| session.again.take());
        let Some((request, by)) = again else {
            return false;
        };
        self.let_go(cx);
        cx.emit(DebuggerEvent::Again(request, by));
        true
    }

    /// The session goes: dropped, its link asks the adapter to end.
    pub(in crate::debug::model::debugger) fn let_go(&mut self, cx: &mut Context<Self>) {
        if let Some(mut session) = self.session.take() {
            session.count();
            if session.link.is_some() {
                self.leaving.push(session.ended.clone());
            }
            if !self.answers.is_empty() {
                self.answers.clear();
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sessions(ended: [bool; 2]) -> [Arc<AtomicBool>; 2] {
        ended.map(|ended| Arc::new(AtomicBool::new(ended)))
    }

    #[test]
    fn the_next_program_waits_for_the_end_of_those_before() {
        let since = Instant::now();
        wait_for(&sessions([true, true]), || false);
        wait_for(&sessions([true, false]), || true);
        assert!(since.elapsed() < Duration::from_secs(1));

        let before = sessions([true, false]);
        let last = before[1].clone();
        let ending = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            last.store(true, Ordering::Release);
        });
        wait_for(&before, || false);
        assert!(before[1].load(Ordering::Acquire));
        ending.join().unwrap();
    }
}
