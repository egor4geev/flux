use std::path::PathBuf;

use flux_run::{RunState, RunTarget, TestId, TestStatus};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, SharedString, UniformListScrollHandle,
    Window,
};

use crate::base::components as ui;
use crate::run::api::RunPanelEvent;
use crate::run::model::tabs::RunTabs;
use crate::run::ui::panel::RunPanel;

impl EventEmitter<RunPanelEvent> for RunPanel {}

impl Focusable for RunPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl RunPanel {
    pub(crate) fn new(
        root: Option<PathBuf>,
        height: ui::BottomIslandHeight,
        cx: &mut Context<Self>,
    ) -> Self {
        // Without their thread, which ends with Flux, the tests would go on.
        cx.on_app_quit(|this: &mut Self, _| {
            for (tests, _) in this.bodies.values().filter_map(|body| body.tests.as_ref()) {
                tests.kill();
            }
            async {}
        })
        .detach();
        Self {
            root,
            tabs: RunTabs::default(),
            bodies: Default::default(),
            starting: Default::default(),
            results: Default::default(),
            ticking: None,
            height,
            resizing: false,
            list: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle(),
        }
    }

    /// Another project in the window: the runs of the old one end.
    pub(crate) fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root;
        self.tabs.clear();
        self.bodies.clear();
        self.starting.clear();
        self.results = Default::default();
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
    }

    pub(crate) fn tabs(&self) -> &RunTabs {
        &self.tabs
    }

    /// How a test, or a group of tests, is doing: running now, or how it ended last.
    pub(crate) fn status(&self, test: &TestId) -> Option<TestStatus> {
        match self.tabs.is_running(test) {
            true => Some(TestStatus::Running),
            false => self.results.get(test),
        }
    }

    /// What a mark in the code stands at runs now.
    pub(crate) fn is_running(&self, target: &RunTarget) -> bool {
        self.tabs.iter().any(|tab| {
            tab.is_active() && tab.request.from_mark && tab.request.config.id == target.config.id
        })
    }

    /// The names of what runs, for the questions before the window closes.
    pub(crate) fn running(&self) -> Vec<String> {
        self.tabs
            .iter()
            .filter(|tab| tab.is_active())
            .map(|tab| tab.request.config.name.clone())
            .collect()
    }

    /// The programs with their processes, for the memory report.
    pub(crate) fn processes(&self, cx: &App) -> Vec<(SharedString, u32)> {
        self.tabs
            .iter()
            .filter(|tab| tab.is_active())
            .filter_map(|tab| {
                let pid = self.bodies.get(&tab.id)?.view.read(cx).shell_pid();
                (pid != 0).then(|| (tab.request.config.name.clone().into(), pid))
            })
            .collect()
    }

    /// Brings a run in front.
    pub(crate) fn activate(&mut self, id: u64, cx: &mut Context<Self>) {
        self.tabs.activate(id);
        self.write_output(id, cx);
        cx.notify();
    }

    /// Closes a tab; what runs there ends.
    pub(crate) fn close(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.contains_focus(window, cx);
        self.tabs.close(id);
        self.bodies.remove(&id);
        self.starting.remove(&id);
        if self.tabs.active().is_none() {
            cx.emit(RunPanelEvent::Hide);
        } else if focused {
            self.focus(window, cx);
        }
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
    }

    /// Shows the output of a test, or of the whole run.
    pub(crate) fn show_test(&mut self, id: u64, test: Option<TestId>, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.shown = test;
        }
        self.write_output(id, cx);
        cx.notify();
    }

    /// Keyboard focus is in the panel, its terminals included.
    pub(crate) fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    /// The panel takes the keyboard: a program gets it, tests leave it to their list.
    pub(crate) fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let program = self.tabs.active().filter(|tab| tab.tests.is_none());
        let body = program.and_then(|tab| self.bodies.get(&tab.id));
        match body {
            Some(body) => window.focus(&body.view.focus_handle(cx)),
            None => window.focus(&self.focus_handle),
        }
        cx.notify();
    }

    /// The run `id` has ended in `state`; it starts again if it was asked to.
    pub(in crate::run::ui::panel) fn end(
        &mut self,
        id: u64,
        state: RunState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let again = self.tabs.end(id, state);
        self.count_run(id);
        self.write_output(id, cx);
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
        if let Some(request) = again {
            self.start(request, gpui::Task::ready(()), window, cx);
        }
    }
}
