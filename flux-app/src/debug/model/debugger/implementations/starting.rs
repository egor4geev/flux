//! From the click to the session: the files are saved, the debuggers are read as they are now, the
//! adapter starts.

use std::sync::atomic::Ordering;

use flux_dap::prepare;
use flux_dap::{AdapterRegistry, DebugError, DebugEvent, DebugRequest, DebugSession, DebugStatus};
use futures::StreamExt;
use futures::channel::mpsc::Receiver;
use gpui::{Context, EntityId, Task};

use super::ending;
use crate::debug::api::DebuggerEvent;
use crate::debug::model::debugger::{Debugger, Pace, Session};
use crate::run::api::StartedBy;

impl Session {
    pub(super) fn new(number: u64, request: DebugRequest, by: StartedBy) -> Self {
        Self {
            number,
            request,
            by,
            taken: false,
            adapter: None,
            state: Default::default(),
            empty_scopes: Default::default(),
            link: None,
            held: Default::default(),
            pace: Pace::Settled,
            fading: None,
            awaited: Default::default(),
            told_to_go: None,
            stepped: None,
            chosen: false,
            frame: None,
            evaluations: Default::default(),
            asked: Default::default(),
            answered: Default::default(),
            breakpoints: Vec::new(),
            saved: Default::default(),
            once: None,
            ended: Default::default(),
            stopping: false,
            again: None,
            launched: None,
            counted: false,
            counting: None,
        }
    }
}

impl Debugger {
    /// Debugs for an agent what the user has approved, with the debuggers they saw. What is debugged
    /// now goes at once: that was on the card too. The number of the new session.
    pub(crate) fn start_for_agent(
        &mut self,
        request: DebugRequest,
        agent: EntityId,
        approved: AdapterRegistry,
        cx: &mut Context<Self>,
    ) -> Option<u64> {
        self.let_go(cx);
        self.adapters_read(approved, None, cx);
        self.start(request, StartedBy::Agent(agent), Task::ready(()), cx);
        self.session().map(Session::number)
    }

    /// Debugs `request`. What is debugged already ends first, and then `request` is asked for once
    /// more ([`DebuggerEvent::Again`]). `ready` — what the start waits for: the files being saved.
    pub(crate) fn start(
        &mut self,
        request: DebugRequest,
        by: StartedBy,
        ready: Task<()>,
        cx: &mut Context<Self>,
    ) {
        if self.is_live() {
            // The files are written whatever becomes of the session.
            ready.detach();
            return self.stop_and_start(request, by, cx);
        }
        self.let_go(cx);
        self.keep_points_of(by.agent(), cx);
        let number = ending::next_number(cx);
        let mut session = Session::new(number, request, by);
        session.adapter = self.adapter_for(&session.request.config).cloned();
        session.state.set_watches(self.watches.clone());
        let ended = session.ended.clone();
        // An agent's program is debugged with what the user has approved.
        let approved = by.agent().map(|_| self.adapters.known.clone());
        self.session = Some(session);
        // It isn't kept in the session: what the adapter still says when the session is gone has to
        // be heard to the end.
        cx.spawn(async move |this, cx| {
            ready.await;
            let Ok(reading) = this.update(cx, |this, cx| this.adapters.read(cx)) else {
                return;
            };
            let (known, error) = reading.await;
            let launched = this.update(cx, |this, cx| {
                if approved.as_ref().is_some_and(|approved| *approved != known) {
                    this.failed(
                        number,
                        DebugError::Settings(
                            ".flux/debug.toml has changed since the start was approved".into(),
                        ),
                        cx,
                    );
                    return None;
                }
                this.adapters_read(known.clone(), error, cx);
                this.launch(number, known, cx)
            });
            let Ok(Some(mut events)) = launched else {
                return;
            };
            while let Some(batch) = events.next().await {
                this.update(cx, |this, cx| this.take(number, batch, cx))
                    .ok();
            }
            ended.store(true, Ordering::Release);
            cx.update(|cx| ending::forget(number, cx)).ok();
        })
        .detach();
        cx.emit(DebuggerEvent::Started);
        cx.emit(DebuggerEvent::Moved);
        cx.notify();
    }

    fn launch(
        &mut self,
        number: u64,
        known: AdapterRegistry,
        cx: &mut Context<Self>,
    ) -> Option<Receiver<Vec<DebugEvent>>> {
        let breakpoints = self.breakpoints_now(None);
        let adapter = |session: &Session| self.adapter_for(&session.request.config).cloned();
        let adapter = self.session.as_ref().and_then(adapter);
        // It may have been stopped while the files were being saved.
        let session = self.session.as_mut().filter(|it| it.number == number)?;
        session.adapter = adapter;
        session.breakpoints = breakpoints.clone();
        let (request, asked) = (session.request.clone(), breakpoints.clone());
        self.leaving.retain(|ended| !ended.load(Ordering::Acquire));
        let leaving = self.leaving.clone();
        let started = DebugSession::start(
            move |preparing| {
                ending::wait_for(&leaving, || preparing.canceled());
                prepare(preparing, &known, &request, &asked)
            },
            breakpoints,
        );
        match started {
            Ok((link, events)) => {
                ending::remember(number, Box::new(link.killer()), cx);
                session.link = Some(link);
                Some(events)
            }
            Err(error) => {
                self.failed(number, error, cx);
                None
            }
        }
    }

    fn failed(&mut self, number: u64, error: DebugError, cx: &mut Context<Self>) {
        let status = DebugStatus::Failed(error);
        self.take(number, vec![DebugEvent::Status(status)], cx);
    }
}
