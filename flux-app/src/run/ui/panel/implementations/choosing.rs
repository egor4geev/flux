//! What is chosen in the list of tests, with the mouse and the keys, and what is done with it.

use flux_run::{RunState, SourcePlace, TestId, TestRun, TestStatus};
use gpui::{App, ClipboardItem, Context, Div, Focusable, Window, prelude::*};

use crate::i18n::tr;
use crate::run::actions::{
    BackToList, CloseGroup, CopyTestName, DebugTest, FindTest, GoToTest, LeaveSearch, OpenGroup,
    RunTest, SelectNext, SelectPrevious, SendTest,
};
use crate::run::api::{RunPanelEvent, RunRequest};
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::{ListSpot, PanelFit, RunPanel};
use crate::terminal::api::TerminalLink;

/// The tests of the run can be run one by one.
pub(in crate::run::ui::panel) fn can_run_one(tab: &RunTab) -> bool {
    !tab.is_active() && tab.tests.as_ref().is_some_and(TestRun::can_select)
}

/// A file that didn't run at all: it stands in the list as a failed test without a name.
pub(in crate::run::ui::panel) fn is_whole_file(test: &TestId) -> bool {
    test.path.is_empty()
}

impl RunPanel {
    /// The list of the tab in front is on the screen.
    pub(in crate::run::ui::panel) fn shows_list(&self) -> bool {
        self.tabs.active().is_some_and(|tab| {
            let in_front = self.lists.get(&tab.id).is_some_and(|it| it.output_in_front);
            has_list(tab) && (self.fit().columns || !in_front)
        })
    }

    /// Its output is.
    pub(in crate::run::ui::panel) fn shows_output(&self) -> bool {
        self.tabs.active().is_some_and(|tab| {
            let in_front = self.lists.get(&tab.id).is_some_and(|it| it.output_in_front);
            !matches!(tab.state, RunState::Failed { .. })
                && (tab.tests.is_none() || self.fit().columns || in_front)
        })
    }

    pub(in crate::run::ui::panel) fn fit(&self) -> PanelFit {
        PanelFit::of(self.width.get(), self.list_share)
    }

    /// The keyboard goes where the panel can use it: to the list while it is on the screen; not to
    /// what has left it.
    pub(in crate::run::ui::panel) fn keep_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let screen = self
            .tabs
            .active()
            .and_then(|tab| self.bodies.get(&tab.id))
            .map(|body| body.view.focus_handle(cx));
        let list = self.list_focus.contains_focused(window, cx);
        let card = self.handoff.card_focus.contains_focused(window, cx);
        let output = screen.is_some_and(|screen| screen.contains_focused(window, cx));
        let idle = self.focus_handle.is_focused(window) && self.shows_list();
        let gone = list && !self.shows_list()
            || output && !self.shows_output()
            || card && self.card().is_none();
        if idle || gone {
            let panel = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                panel.update(cx, |panel, cx| panel.focus(window, cx)).ok();
            });
        }
    }

    pub(in crate::run::ui::panel) fn spot(&self) -> Option<(u64, ListSpot)> {
        let tab = self.tabs.active()?;
        let list = self.lists.get(&tab.id)?;
        Some((tab.id, list.spot(tab.shown.as_ref())))
    }

    /// The keyboard comes to a line of the list; a test, or the whole run, shows its output.
    pub(in crate::run::ui::panel) fn choose(
        &mut self,
        id: u64,
        spot: ListSpot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(list) = self.lists.get_mut(&id) else {
            return;
        };
        let test = match spot {
            ListSpot::Group(group) => {
                list.group = Some(group);
                return cx.notify();
            }
            ListSpot::All => None,
            ListSpot::Test(test) => Some(test),
        };
        list.group = None;
        // It is where the user is already.
        list.shown = test.clone();
        self.show_test(id, test, cx);
        if self.drawn.is_some() {
            self.go_to_top(window, cx);
        }
    }

    /// The search or a filter changed. With the chosen test gone from the list, the first one that is
    /// left is chosen: the output beside the list is always of something in it. A search shows what it
    /// has found even in place of the whole run, whose row never leaves the list.
    pub(in crate::run::ui::panel) fn follow_sifting(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some((tab, run)) = self
            .tabs
            .active()
            .and_then(|tab| Some((tab, tab.tests.as_ref()?)))
        else {
            return;
        };
        let Some(list) = self.lists.get_mut(&tab.id) else {
            return;
        };
        let shown = tab.shown.as_ref();
        list.update(run, shown, tab.started_at, self.changes, cx);
        let searched = shown.is_none() && !list.search.read(cx).text().trim().is_empty();
        if !searched && ListSpot::of(shown).line(&list.rows).is_some() {
            return;
        }
        let first = list.rows.iter().find(|row| row.group.is_none());
        let first = first.map(|row| row.id.clone());
        if first.as_ref() == shown {
            return;
        }
        list.group = None;
        list.shown = first.clone();
        let id = tab.id;
        self.show_test(id, first, cx);
    }

    /// The other of the two in a narrow panel: the output or the tests.
    pub(in crate::run::ui::panel) fn bring_output(
        &mut self,
        id: u64,
        output: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(list) = self.lists.get_mut(&id) {
            list.output_in_front = output;
            cx.notify();
        }
    }

    pub(in crate::run::ui::panel) fn toggle_group(
        &mut self,
        id: u64,
        group: &TestId,
        cx: &mut Context<Self>,
    ) {
        if let Some(list) = self.lists.get_mut(&id) {
            list.toggle(group);
            list.group = Some(group.clone());
            cx.notify();
        }
    }

    fn step(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, spot)) = self.spot() else {
            return;
        };
        let next = spot.step(&self.lists[&id].rows, down);
        self.lists[&id].reveal(&next);
        self.choose(id, next, window, cx);
    }

    /// ← closes the group and → opens it; at a test, and at an open group, they go to the group and
    /// into it.
    fn fold(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, spot)) = self.spot() else {
            return;
        };
        let list = &self.lists[&id];
        match (&spot, open) {
            (ListSpot::Group(group), _) if list.folded.contains(group) == open => {
                self.toggle_group(id, &group.clone(), cx)
            }
            (ListSpot::Group(_), true) => self.step(true, window, cx),
            (ListSpot::Test(_), false) => {
                if let Some(group) = spot.group(&list.rows) {
                    list.reveal(&group);
                    self.choose(id, group, window, cx);
                }
            }
            _ => {}
        }
    }

    /// ⏎, a double click: where the test failed, else where it is written; a group closes or opens.
    pub(in crate::run::ui::panel) fn open_spot(
        &mut self,
        id: u64,
        spot: &ListSpot,
        cx: &mut Context<Self>,
    ) {
        match spot {
            ListSpot::All => {}
            ListSpot::Group(group) => self.toggle_group(id, group, cx),
            ListSpot::Test(test) => self.open_test(id, test, cx),
        }
    }

    fn open_test(&mut self, id: u64, test: &TestId, cx: &mut Context<Self>) {
        let run = self.tabs.get(id).and_then(|tab| tab.tests.as_ref());
        let (Some(run), Some(root)) = (run, self.root.clone()) else {
            return;
        };
        let known = run.place(test).cloned();
        if run.status(test) == Some(TestStatus::Failed)
            && let Some(place) = known
        {
            return cx.emit(RunPanelEvent::OpenLink(link(place)));
        }
        let test = test.clone();
        let looking = cx
            .background_executor()
            .spawn(async move { flux_run::locate_test(&root, &test).or(known) });
        self.locating = Some(cx.spawn(async move |this, cx| {
            let place = looking.await;
            this.update(cx, |_, cx| {
                cx.emit(match place {
                    Some(place) => RunPanelEvent::OpenLink(link(place)),
                    None => RunPanelEvent::Say(tr("The code of the test wasn’t found").into()),
                })
            })
            .ok();
        }));
    }

    /// Runs what stands at the line once more: the test, the tests of the group, all of them.
    pub(in crate::run::ui::panel) fn run_spot(
        &mut self,
        id: u64,
        spot: &ListSpot,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get(id) else {
            return;
        };
        let only = match spot {
            ListSpot::All => return self.restart(id, cx),
            _ if !can_run_one(tab) => return,
            ListSpot::Test(test) => vec![test.clone()],
            // By their names: not every runner is told a group.
            ListSpot::Group(group) => {
                let run = tab.tests.iter();
                run.flat_map(|run| tests_of(run, group)).collect()
            }
        };
        if !only.is_empty() {
            let request = tab.request.with_only(only);
            cx.emit(RunPanelEvent::Run(Box::new(request)));
        }
    }

    /// The test can be debugged by itself.
    pub(in crate::run::ui::panel) fn can_debug_one(
        &self,
        tab: &RunTab,
        test: &TestId,
        cx: &App,
    ) -> bool {
        can_run_one(tab)
            && !is_whole_file(test)
            && (self.can_debug.as_ref()).is_some_and(|can| can(&tab.request.config, cx))
    }

    pub(in crate::run::ui::panel) fn debug_test(
        &mut self,
        id: u64,
        test: &TestId,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tabs.get(id)
            && self.can_debug_one(tab, test, cx)
        {
            let config = Box::new(tab.request.config.clone());
            cx.emit(RunPanelEvent::Debug(config, test.clone()));
        }
    }

    pub(in crate::run::ui::panel) fn copy_name(
        &self,
        id: u64,
        spot: &ListSpot,
        cx: &mut Context<Self>,
    ) {
        let run = self.tabs.get(id).and_then(|tab| tab.tests.as_ref());
        let (ListSpot::Group(it) | ListSpot::Test(it)) = spot else {
            return;
        };
        if let Some(run) = run {
            cx.write_to_clipboard(ClipboardItem::new_string(run.group_label(it)));
        }
    }

    /// The tests of the project, from the empty panel.
    pub(in crate::run::ui::panel) fn run_project_tests(&mut self, cx: &mut Context<Self>) {
        if let Some(config) = self.project_tests.clone() {
            let request = RunRequest::configuration(config);
            cx.emit(RunPanelEvent::Run(Box::new(request)));
        }
    }

    /// ⎋ in the search: the text goes, then the search is left.
    fn leave_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.tabs.active().and_then(|tab| self.lists.get(&tab.id));
        match list {
            Some(list) if !list.search.read(cx).is_empty() => {
                list.search.update(cx, |search, cx| search.set_text("", cx))
            }
            _ => window.focus(&self.list_focus),
        }
        cx.notify();
    }

    fn find_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.spot() else {
            return cx.propagate();
        };
        self.bring_output(id, false, cx);
        let list = &self.lists[&id];
        list.search.update(cx, |search, cx| search.select_all(cx));
        window.focus(&list.search.focus_handle(cx));
        cx.notify();
    }

    pub(in crate::run::ui::panel) fn list_actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &SelectNext, window, cx| this.step(true, window, cx)))
            .on_action(
                cx.listener(|this, _: &SelectPrevious, window, cx| this.step(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &CloseGroup, window, cx| this.fold(false, window, cx)))
            .on_action(cx.listener(|this, _: &OpenGroup, window, cx| this.fold(true, window, cx)))
            .on_action(cx.listener(|this, _: &FindTest, window, cx| this.find_test(window, cx)))
            .on_action(
                cx.listener(|this, _: &LeaveSearch, window, cx| this.leave_search(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &BackToList, window, _| window.focus(&this.list_focus)),
            )
            .on_action(cx.listener(|this, _: &GoToTest, _, cx| {
                if let Some((id, spot)) = this.spot() {
                    this.open_spot(id, &spot, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &RunTest, _, cx| {
                if let Some((id, spot)) = this.spot() {
                    this.run_spot(id, &spot, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &DebugTest, _, cx| {
                if let Some((id, ListSpot::Test(test))) = this.spot() {
                    this.debug_test(id, &test, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CopyTestName, _, cx| {
                if let Some((id, spot)) = this.spot() {
                    this.copy_name(id, &spot, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SendTest, _, cx| {
                if let Some((id, ListSpot::Test(test))) = this.spot() {
                    this.send_failed(id, test, cx);
                }
            }))
    }
}

/// The tab has tests to list: not a program, and the run could start.
pub(in crate::run::ui::panel) fn has_list(tab: &RunTab) -> bool {
    tab.tests.is_some() && !matches!(tab.state, RunState::Failed { .. })
}

/// The tests listed under a group.
fn tests_of(run: &TestRun, group: &TestId) -> Vec<TestId> {
    run.rows(Default::default(), "", &Default::default())
        .into_iter()
        .skip_while(|row| row.group.is_none() || row.id != *group)
        .skip(1)
        .take_while(|row| row.group.is_none())
        .map(|row| row.id)
        .filter(|test| !is_whole_file(test))
        .collect()
}

fn link(place: SourcePlace) -> TerminalLink {
    TerminalLink::File {
        path: place.path,
        line: place.line,
        column: place.column,
    }
}
