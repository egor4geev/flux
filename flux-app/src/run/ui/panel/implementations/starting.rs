//! Starting a run: what it takes is read off the UI thread, then tests get their process and a
//! screen for the output, a program gets a terminal.

use flux_run::{RunError, RunState, TestEvent, TestId, TestLaunch, TestProcess, TestRun};
use futures::StreamExt;
use gpui::{Context, Entity, Task, Window};

use crate::base::telemetry::{self, Metric};
use crate::run::api::{RunPanelEvent, RunRequest};
use crate::run::model::launching::{Prepared, prepare};
use crate::run::ui::panel::{RunBody, RunPanel};
use crate::terminal::TerminalView;
use crate::terminal::api::{SpawnSpec, TerminalViewEvent};

impl RunPanel {
    /// Runs `request` in its tab, which comes in front. What of it still runs is stopped first, and
    /// then `request` is asked for once more ([`RunPanelEvent::Run`]). `ready` — what the run waits
    /// for: the files being saved.
    pub(crate) fn start(
        &mut self,
        request: RunRequest,
        ready: Task<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let running = self
            .tabs
            .iter()
            .find(|tab| tab.is_active() && tab.request.is_same(&request))
            .map(|tab| tab.id);
        if let Some(id) = running {
            // The files are written whatever becomes of the run.
            ready.detach();
            if request.by.agent().is_none() {
                self.activate(id, cx);
            }
            return self.ask_to_stop(id, Some(request), cx);
        }
        let (id, closed) = self.tabs.open(request.clone());
        for id in closed {
            self.bodies.remove(&id);
        }
        let starting = cx.spawn_in(window, async move |this, cx| {
            ready.await;
            let preparing = cx
                .background_executor()
                .spawn(async move { prepare(&request, &root) });
            let prepared = preparing.await;
            this.update_in(cx, |this, window, cx| this.begin(id, prepared, window, cx))
                .ok();
        });
        self.starting.insert(id, starting);
        self.tick(cx);
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
    }

    fn begin(
        &mut self,
        id: u64,
        prepared: Result<Prepared, RunError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.starting.remove(&id);
        let begun = prepared.and_then(|prepared| match prepared {
            Prepared::Tests(launch) => self.begin_tests(id, launch, window, cx),
            Prepared::Program { before, main } => self.begin_program(id, before, main, window, cx),
        });
        match begun {
            Ok(()) => telemetry::record_milestone(Metric::FirstRunOrDebug),
            Err(error) => self.end(id, RunState::Failed { error }, cx),
        }
        cx.notify();
    }

    /// Only the failed tests of the run `id` once more.
    pub(crate) fn rerun_failed(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(id).filter(|tab| !tab.is_active()) else {
            return;
        };
        let failed: Vec<TestId> = tab
            .tests
            .iter()
            .filter(|run| run.can_rerun_failed())
            .flat_map(TestRun::failed)
            .collect();
        if !failed.is_empty() {
            let request = tab.request.with_only(failed);
            cx.emit(RunPanelEvent::Run(Box::new(request)));
        }
    }

    fn begin_tests(
        &mut self,
        id: u64,
        launch: TestLaunch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), RunError> {
        let Some(tab) = self.tabs.get_mut(id) else {
            return Ok(());
        };
        tab.tests = Some(TestRun::new(&launch));
        let (process, mut events) = TestProcess::spawn(launch)?;
        tab.shown = None;
        let taking = cx.spawn_in(window, async move |this, cx| {
            while let Some(batch) = events.next().await {
                if this
                    .update(cx, |this, cx| this.take(id, batch, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let screen = self
            .bodies
            .remove(&id)
            .filter(|body| body.tests.is_some())
            .map(|body| body.view);
        let view = match screen {
            Some(view) => {
                view.update(cx, |view, cx| view.reset(cx));
                view
            }
            None => TerminalView::display(self.root.clone(), window, cx),
        };
        let mut body = Self::body(id, view, window, cx);
        body.tests = Some((process, taking));
        self.bodies.insert(id, body);
        Ok(())
    }

    /// What the tests told since the last time.
    fn take(&mut self, id: u64, events: Vec<TestEvent>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        let Some(run) = &mut tab.tests else {
            return;
        };
        let mut ended = None;
        let mut changed = false;
        for event in events {
            match &event {
                TestEvent::State(state @ (RunState::Building | RunState::Running)) => {
                    tab.state = state.clone();
                }
                TestEvent::State(state) => ended = Some(state.clone()),
                TestEvent::Started(_) => changed = true,
                TestEvent::Finished(result) => {
                    self.results.set(&result.test, Some(result.status));
                    changed = true;
                }
                TestEvent::Scope { .. }
                | TestEvent::Whole(_)
                | TestEvent::Planned(_)
                | TestEvent::Output(_)
                | TestEvent::TestOutput { .. } => {}
            }
            run.apply(event);
        }
        if let Some(state) = ended {
            return self.end(id, state, cx);
        }
        self.write_output(id, cx);
        if changed {
            cx.emit(RunPanelEvent::TestsChanged);
        }
        cx.notify();
    }

    fn begin_program(
        &mut self,
        id: u64,
        mut before: Option<SpawnSpec>,
        mut main: SpawnSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), RunError> {
        let Some(tab) = self.tabs.get_mut(id) else {
            return Ok(());
        };
        tab.tests = None;
        for program in before.iter_mut().chain([&mut main]) {
            program.transcript = Some(tab.output.clone());
        }
        let (first, next, state) = match before {
            Some(before) => (before, Some(main), RunState::Building),
            None => (main, None, RunState::Running),
        };
        let failed = |error: std::io::Error| RunError::SpawnFailed(error.to_string());
        let terminal = self
            .bodies
            .remove(&id)
            .filter(|body| body.tests.is_none())
            .map(|body| body.view);
        let view = match terminal {
            Some(view) => {
                view.update(cx, |view, cx| view.run(first, window, cx))
                    .map_err(failed)?;
                view
            }
            None => {
                TerminalView::spawn_with(first, self.root.clone(), window, cx).map_err(failed)?
            }
        };
        tab.state = state;
        let mut body = Self::body(id, view, window, cx);
        body.next = next;
        self.bodies.insert(id, body);
        Ok(())
    }

    fn body(
        id: u64,
        view: Entity<TerminalView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> RunBody {
        let events = cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
            this.on_view_event(id, event, window, cx)
        });
        RunBody {
            view,
            _view_events: events,
            next: None,
            tests: None,
            written: (None, 0),
        }
    }

    fn on_view_event(
        &mut self,
        id: u64,
        event: &TerminalViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TerminalViewEvent::ProcessEnded(code) => self.program_ended(id, *code, window, cx),
            TerminalViewEvent::OpenLink(link) => cx.emit(RunPanelEvent::OpenLink(link.clone())),
            TerminalViewEvent::RestartRequested => self.restart(id, cx),
            TerminalViewEvent::TitleChanged
            | TerminalViewEvent::Bell
            | TerminalViewEvent::Exited
            | TerminalViewEvent::Focused => {}
        }
    }

    /// The program in the terminal has ended: after what runs before a configuration, the
    /// configuration's own turn.
    fn program_ended(
        &mut self,
        id: u64,
        code: Option<i32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = self
            .bodies
            .get_mut(&id)
            .and_then(|body| Some((body.view.clone(), body.next.take()?)));
        let stopped = self.tabs.get(id).is_none_or(|tab| tab.stopped_at.is_some());
        let state = match next.filter(|_| code == Some(0) && !stopped) {
            Some((view, main)) => match view.update(cx, |view, cx| view.run(main, window, cx)) {
                Ok(()) => {
                    if let Some(tab) = self.tabs.get_mut(id) {
                        tab.state = RunState::Running;
                    }
                    return cx.notify();
                }
                Err(error) => RunState::Failed {
                    error: RunError::SpawnFailed(error.to_string()),
                },
            },
            None => RunState::Exited { code },
        };
        self.end(id, state, cx);
    }
}
