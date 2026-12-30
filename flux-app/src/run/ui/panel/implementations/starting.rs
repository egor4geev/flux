//! Starting a run: what it takes is read off the UI thread, then tests get their process and a
//! screen for the output, a program gets a terminal.

use flux_run::{RunError, RunState, TestEvent, TestLaunch, TestProcess, TestRun};
use futures::StreamExt;
use gpui::{Context, Entity, Task, Window};

use crate::base::telemetry::{self, Metric};
use crate::run::api::{RunPanelEvent, RunRequest};
use crate::run::model::launching::{Prepared, explain, prepare};
use crate::run::ui::panel::{RunBody, RunPanel};
use crate::terminal::TerminalView;
use crate::terminal::api::{SpawnSpec, TerminalViewEvent};

impl RunPanel {
    /// Runs `request` in its tab, which comes in front. What of it still runs is stopped first.
    /// `ready` — what the run waits for: the files being saved.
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
            self.tabs.activate(id);
            return self.restart(id, window, cx);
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
        self.tick(window, cx);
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
            Err(error) => {
                let message = explain(&error);
                self.end(id, RunState::Failed { message }, window, cx);
            }
        }
        cx.notify();
    }

    /// Only the failed tests of the run `id` once more.
    pub(crate) fn rerun_failed(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let failed = match self.tabs.get(id) {
            Some(tab) if !tab.is_active() => tab.tests.as_ref().map(TestRun::failed),
            _ => None,
        };
        let launch = self.bodies.get(&id).and_then(|body| body.launch.clone());
        let (Some(failed), Some(launch)) = (failed.filter(|failed| !failed.is_empty()), launch)
        else {
            return;
        };
        let Some(request) = self.tabs.get(id).map(|tab| tab.request.clone()) else {
            return;
        };
        let (id, _) = self.tabs.open(request);
        self.begin(id, Ok(Prepared::Tests(launch.only(&failed))), window, cx);
        self.tick(window, cx);
        cx.emit(RunPanelEvent::TestsChanged);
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
        let (process, mut events) = TestProcess::spawn(launch.clone())?;
        tab.tests = Some(TestRun::new(&launch));
        tab.shown = None;
        let taking = cx.spawn_in(window, async move |this, cx| {
            while let Some(batch) = events.next().await {
                let taken = this.update_in(cx, |this, window, cx| this.take(id, batch, window, cx));
                if taken.is_err() {
                    break;
                }
            }
        });
        let screen = self
            .bodies
            .remove(&id)
            .filter(|body| body.launch.is_some())
            .map(|body| body.view);
        let view = match screen {
            Some(view) => {
                view.update(cx, |view, cx| view.reset(cx));
                view
            }
            None => TerminalView::display(self.root.clone(), window, cx),
        };
        let mut body = Self::body(id, view, window, cx);
        body.launch = Some(launch);
        body.tests = Some((process, taking));
        self.bodies.insert(id, body);
        Ok(())
    }

    /// What the tests told since the last time.
    fn take(
        &mut self,
        id: u64,
        events: Vec<TestEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
                | TestEvent::Planned(_)
                | TestEvent::Output(_)
                | TestEvent::TestOutput { .. } => {}
            }
            run.apply(event);
        }
        if let Some(state) = ended {
            return self.end(id, state, window, cx);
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
        before: Option<SpawnSpec>,
        main: SpawnSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), RunError> {
        let Some(tab) = self.tabs.get_mut(id) else {
            return Ok(());
        };
        tab.tests = None;
        let (first, next, state) = match before {
            Some(before) => (before, Some(main), RunState::Building),
            None => (main, None, RunState::Running),
        };
        let failed = |error: std::io::Error| RunError::SpawnFailed(error.to_string());
        let terminal = self
            .bodies
            .remove(&id)
            .filter(|body| body.launch.is_none())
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
            launch: None,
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
            TerminalViewEvent::RestartRequested => self.restart(id, window, cx),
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
                    message: explain(&RunError::SpawnFailed(error.to_string())),
                },
            },
            None => RunState::Exited { code },
        };
        self.end(id, state, window, cx);
    }
}
