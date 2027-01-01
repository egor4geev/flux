use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_run::{RunConfig, RunKind, RunState, RunTarget, TestId, TestStatus};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, ScrollHandle, SharedString, Window,
};

use super::ending::end_at_quit;
use crate::base::components as ui;
use crate::run::api::RunPanelEvent;
use crate::run::model::tabs::RunTabs;
use crate::run::model::toolbar::MovedConfig;
use crate::run::ui::panel::{Handoff, RunPanel};
use crate::terminal::confirm_terminate;

/// The tests have this much of the panel's width until their edge is moved.
pub(super) const LIST_SHARE: f32 = 0.39;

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
        cx.on_app_quit(|this: &mut Self, cx| end_at_quit(this.bodies.values().collect(), cx))
            .detach();
        cx.on_release(|this, cx| this.let_all_go(cx)).detach();
        Self {
            root,
            tabs: RunTabs::default(),
            bodies: Default::default(),
            starting: Default::default(),
            results: Default::default(),
            ticking: None,
            height,
            resizing: false,
            focus_handle: cx.focus_handle(),
            project_tests: None,
            can_debug: None,
            chats: HashMap::new(),
            lists: Default::default(),
            list_focus: cx.focus_handle(),
            list_share: LIST_SHARE,
            menu: None,
            changes: 0,
            locating: None,
            handoff: Handoff {
                target: Default::default(),
                card: None,
                card_focus: cx.focus_handle(),
                sending: None,
                sent: Vec::new(),
            },
            width: Default::default(),
            tabs_scroll: ScrollHandle::new(),
            tab_in_sight: None,
            filters: Default::default(),
            panes: Default::default(),
            to_top: false,
            drawn: None,
        }
    }

    /// Another project in the window: the runs of the old one end.
    pub(crate) fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root;
        self.let_all_go(cx);
        self.results = Default::default();
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
    }

    /// The file with the configurations was written: the tabs run what they have become.
    pub(crate) fn configs_saved(&mut self, moved: &[MovedConfig], cx: &mut Context<Self>) {
        self.tabs.move_configs(moved);
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
    }

    /// The configurations of the project, the saved ones first: the empty panel offers to run its
    /// tests.
    pub(crate) fn set_configs(&mut self, configs: &[RunConfig], cx: &mut Context<Self>) {
        let tests = configs.iter().find(|config| config.kind == RunKind::Test);
        if self.project_tests.as_ref() != tests {
            self.project_tests = tests.cloned();
            cx.notify();
        }
    }

    /// Asked of a configuration before its tests are offered to be debugged.
    pub(crate) fn set_can_debug(&mut self, can: impl Fn(&RunConfig, &App) -> bool + 'static) {
        self.can_debug = Some(Rc::new(can));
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

    /// Closes a tab, and what runs there ends: a program after the question a terminal's tab asks,
    /// tests at once.
    pub(crate) fn close(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(id) else {
            return;
        };
        if !tab.is_active() || tab.is_test() {
            return self.remove(id, window, cx);
        }
        let program = tab.request.config.name.clone();
        let confirmed = confirm_terminate(&[program], window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if confirmed.await {
                this.update_in(cx, |this, window, cx| this.remove(id, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn remove(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.contains_focus(window, cx);
        self.let_go(id, cx);
        if let Some(id) = self.tabs.active().map(|tab| tab.id) {
            self.write_output(id, cx);
        }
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
            None if self.shows_list() => window.focus(&self.list_focus),
            None => window.focus(&self.focus_handle),
        }
        cx.notify();
    }

    /// The run `id` has ended in `state`; what was to start after it does.
    pub(in crate::run::ui::panel) fn end(
        &mut self,
        id: u64,
        state: RunState,
        cx: &mut Context<Self>,
    ) {
        let again = self.tabs.end(id, state);
        if let Some(run) = self.tabs.get(id).and_then(|tab| tab.tests.as_ref()) {
            self.results.forget_gone(run);
        }
        self.count_run(id);
        self.write_output(id, cx);
        cx.emit(RunPanelEvent::TestsChanged);
        cx.notify();
        if let Some(request) = again {
            cx.emit(RunPanelEvent::Run(Box::new(request)));
        }
    }
}
