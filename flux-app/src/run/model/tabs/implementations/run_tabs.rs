use std::time::Instant;

use flux_run::{RunConfig, RunState, TestId};

use crate::run::api::RunRequest;
use crate::run::model::tabs::{RunTab, RunTabs};

/// More runs than this aren't kept: the oldest of those that have ended goes.
const MAX_TABS: usize = 8;

impl RunTabs {
    /// The tab for a new run of `request`, in front from now on: the one of its last run; for a mark
    /// in the code, one of an ended run from a mark; else a new one. `closed` are the tabs that
    /// went to make room.
    pub(in crate::run) fn open(&mut self, request: RunRequest) -> (u64, Vec<u64>) {
        let reused = self
            .list
            .iter()
            .position(|tab| tab.request.is_same(&request))
            .or_else(|| {
                self.list
                    .iter()
                    .position(|tab| request.from_mark && tab.request.from_mark && !tab.is_active())
            });
        if let Some(index) = reused {
            let tab = &mut self.list[index];
            // The tests stay in sight until the new ones are known.
            let tests = tab.tests.take();
            *tab = RunTab {
                tests,
                ..RunTab::new(tab.id, request)
            };
            self.active = Some(tab.id);
            return (tab.id, Vec::new());
        }
        self.opened += 1;
        let id = self.opened;
        self.list.push(RunTab::new(id, request));
        self.active = Some(id);
        let mut closed = Vec::new();
        while self.list.len() > MAX_TABS
            && let Some(oldest) = self.list.iter().position(|tab| !tab.is_active())
        {
            closed.push(self.list.remove(oldest).id);
        }
        (id, closed)
    }

    /// The tab goes; the one next to it comes in front.
    pub(in crate::run) fn close(&mut self, id: u64) {
        let Some(index) = self.list.iter().position(|tab| tab.id == id) else {
            return;
        };
        self.list.remove(index);
        if self.active == Some(id) {
            self.active = self
                .list
                .get(index)
                .or_else(|| self.list.last())
                .map(|tab| tab.id);
        }
    }

    pub(crate) fn activate(&mut self, id: u64) {
        if self.get(id).is_some() {
            self.active = Some(id);
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &RunTab> {
        self.list.iter()
    }

    pub(crate) fn get(&self, id: u64) -> Option<&RunTab> {
        self.list.iter().find(|tab| tab.id == id)
    }

    pub(in crate::run) fn get_mut(&mut self, id: u64) -> Option<&mut RunTab> {
        self.list.iter_mut().find(|tab| tab.id == id)
    }

    /// The tab in front.
    pub(crate) fn active(&self) -> Option<&RunTab> {
        self.get(self.active?)
    }

    pub(crate) fn any_active(&self) -> bool {
        self.list.iter().any(RunTab::is_active)
    }

    /// The run of a configuration.
    pub(crate) fn of(&self, config: &RunConfig) -> Option<&RunTab> {
        let request = RunRequest::configuration(config.clone());
        self.list.iter().find(|tab| tab.request.is_same(&request))
    }

    /// The run of a configuration that was started last and still goes on; the runs from marks in
    /// the code aside.
    pub(crate) fn last_configuration(&self) -> Option<&RunTab> {
        self.list
            .iter()
            .filter(|tab| tab.is_active() && !tab.request.from_mark)
            .max_by_key(|tab| tab.started_at)
    }

    /// The test is running now, in any of the tabs.
    pub(crate) fn is_running(&self, test: &TestId) -> bool {
        self.list.iter().any(|tab| tab.is_running(test))
    }

    /// The run to stop by the key: the one in front of the panel in sight (`seen`), else the one the
    /// capsule shows, else, from a mark in the code, the last one started.
    pub(crate) fn to_stop(&self, seen: bool, capsule: Option<u64>) -> Option<u64> {
        let front = self.active.filter(|_| seen);
        let runs = |id: &u64| self.get(*id).is_some_and(RunTab::is_active);
        let last = || {
            let running = self.list.iter().filter(|tab| tab.is_active());
            running.max_by_key(|tab| tab.started_at).map(|tab| tab.id)
        };
        front.into_iter().chain(capsule).find(runs).or_else(last)
    }

    /// The run `id` is to end; `again` — what the tab runs after that: the same, maybe changed since
    /// it was started. How many times it was asked, this one included; 0 — it isn't running.
    pub(in crate::run) fn ask_to_stop(&mut self, id: u64, again: Option<RunRequest>) -> usize {
        let Some(tab) = self.get_mut(id).filter(|tab| tab.is_active()) else {
            return 0;
        };
        tab.again = again;
        match tab.stopped_at {
            Some(_) => 2,
            None => {
                tab.stopped_at = Some(Instant::now());
                1
            }
        }
    }

    /// The run `id` has ended in `state`; what to start again, if it was asked to.
    pub(in crate::run) fn end(&mut self, id: u64, state: RunState) -> Option<RunRequest> {
        let tab = self.get_mut(id).filter(|tab| tab.is_active())?;
        tab.end(state);
        tab.again.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration(id: &str, name: &str) -> RunRequest {
        let mut config = RunConfig::new_project(id, name);
        config.command = "cargo run".into();
        RunRequest::configuration(config)
    }

    fn mark(name: &str) -> RunRequest {
        RunRequest {
            from_mark: true,
            asked: Some(TestId::new("src/lib.rs", [name])),
            ..configuration(&format!("mark-{name}"), name)
        }
    }

    fn names(tabs: &RunTabs) -> Vec<&str> {
        tabs.iter()
            .map(|tab| tab.request.config.name.as_str())
            .collect()
    }

    #[test]
    fn a_configuration_keeps_its_tab_and_marks_share_one() {
        let mut tabs = RunTabs::default();
        let (server, _) = tabs.open(configuration("proj-1", "Server"));
        let (reads, _) = tabs.open(mark("reads"));
        // Another test while this one runs has a tab of its own.
        let (waits, _) = tabs.open(mark("waits"));
        assert_eq!(names(&tabs), ["Server", "reads", "waits"]);
        tabs.end(reads, RunState::Exited { code: Some(0) });
        assert_eq!(tabs.open(mark("parses")).0, reads);
        assert_eq!(names(&tabs), ["Server", "parses", "waits"]);
        // The same test again goes where it was, whatever has ended.
        tabs.end(waits, RunState::Exited { code: Some(0) });
        tabs.end(reads, RunState::Exited { code: Some(0) });
        assert_eq!(tabs.open(mark("waits")).0, waits);
        tabs.end(server, RunState::Exited { code: Some(1) });
        assert_eq!(tabs.open(configuration("proj-1", "Server")).0, server);
        // The id of a deleted configuration went to another one.
        assert_ne!(tabs.open(configuration("proj-1", "Client")).0, server);
    }

    #[test]
    fn the_oldest_ended_run_makes_room() {
        let mut tabs = RunTabs::default();
        let ids: Vec<u64> = (0..MAX_TABS)
            .map(|n| tabs.open(configuration(&format!("proj-{n}"), "Run")).0)
            .collect();
        // Nothing has ended: nothing goes.
        assert!(tabs.open(configuration("proj-20", "Run")).1.is_empty());
        tabs.end(ids[3], RunState::Exited { code: Some(0) });
        tabs.end(ids[5], RunState::Exited { code: Some(0) });
        let (last, closed) = tabs.open(configuration("proj-21", "Run"));
        assert_eq!(closed, [ids[3], ids[5]]);
        assert_eq!(tabs.iter().count(), MAX_TABS);
        assert_eq!(tabs.active().map(|tab| tab.id), Some(last));
        tabs.close(last);
        assert!(tabs.active().is_some());
    }

    #[test]
    fn a_stopped_run_is_no_failure_and_starts_again_once() {
        let mut tabs = RunTabs::default();
        let (id, _) = tabs.open(configuration("proj-1", "Server"));
        assert_eq!(tabs.ask_to_stop(id, None), 1);
        assert_eq!(tabs.ask_to_stop(id, None), 2);
        assert!(tabs.end(id, RunState::Exited { code: None }).is_none());
        let tab = tabs.get(id).unwrap();
        assert!(tab.is_stopped() && !tab.is_failed());
        let again = || Some(configuration("proj-1", "Server"));
        assert_eq!(tabs.ask_to_stop(id, again()), 0);

        tabs.open(configuration("proj-1", "Server"));
        tabs.ask_to_stop(id, again());
        assert!(tabs.end(id, RunState::Exited { code: None }).is_some());
        assert!(tabs.end(id, RunState::Exited { code: None }).is_none());

        // Stop after Restart: it only stops.
        tabs.open(configuration("proj-1", "Server"));
        tabs.ask_to_stop(id, again());
        tabs.ask_to_stop(id, None);
        assert!(tabs.end(id, RunState::Exited { code: None }).is_none());

        tabs.open(configuration("proj-1", "Server"));
        tabs.end(id, RunState::Exited { code: Some(101) });
        assert!(tabs.get(id).unwrap().is_failed());
    }

    #[test]
    fn a_command_changed_while_it_runs_is_the_one_that_starts_again() {
        let mut tabs = RunTabs::default();
        let (id, _) = tabs.open(configuration("proj-1", "Server"));
        let mut changed = configuration("proj-1", "Server");
        changed.config.command = "cargo run --release".into();
        tabs.ask_to_stop(id, Some(changed));
        let again = tabs.end(id, RunState::Exited { code: None }).unwrap();
        assert_eq!(again.config.command, "cargo run --release");
        assert_eq!(tabs.open(again).0, id);
    }

    #[test]
    fn the_key_stops_what_is_in_sight() {
        let mut tabs = RunTabs::default();
        assert_eq!(tabs.to_stop(true, None), None);
        let (server, _) = tabs.open(configuration("proj-1", "Server"));
        let (reads, _) = tabs.open(mark("reads"));
        // The test is in front of the panel; the capsule shows the server.
        assert_eq!(tabs.to_stop(true, Some(server)), Some(reads));
        assert_eq!(tabs.to_stop(false, Some(server)), Some(server));
        tabs.end(reads, RunState::Exited { code: Some(0) });
        assert_eq!(tabs.to_stop(true, Some(server)), Some(server));
        tabs.end(server, RunState::Exited { code: Some(0) });
        assert_eq!(tabs.to_stop(true, Some(server)), None);
        // Only what a mark started goes on, and the panel is hidden.
        tabs.open(mark("reads"));
        assert_eq!(tabs.to_stop(false, Some(server)), Some(reads));
    }

    #[test]
    fn a_test_asked_for_runs_from_the_click() {
        let mut tabs = RunTabs::default();
        let (id, _) = tabs.open(mark("reads"));
        let reads = TestId::new("src/lib.rs", ["reads"]);
        assert!(tabs.is_running(&reads));
        assert!(!tabs.is_running(&TestId::new("src/lib.rs", ["waits"])));
        tabs.end(id, RunState::Exited { code: Some(101) });
        assert!(!tabs.is_running(&reads));
        // Of a group that is run once more only the failed tests are.
        let mut group = mark("parser");
        group.asked = Some(TestId::new("src/lib.rs", ["parser"]));
        let trims = TestId::new("src/lib.rs", ["parser", "trims"]);
        tabs.open(group.with_only(vec![trims.clone()]));
        assert!(tabs.is_running(&trims));
        assert!(!tabs.is_running(&TestId::new("src/lib.rs", ["parser", "reads"])));
    }
}
