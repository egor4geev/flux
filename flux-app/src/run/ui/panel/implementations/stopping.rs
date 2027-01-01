//! Stopping a run and starting it again, the clock of the runs, and what telemetry counts of them.

use std::time::Duration;

use flux_run::RunState;
use gpui::Context;

use super::ending::GRACE;
use crate::base::telemetry::{self, EventValue, Metric};
use crate::run::api::{RunPanelEvent, RunRequest, StartedBy, StoppedBy};
use crate::run::ui::panel::RunPanel;

/// The times on the screen go by seconds.
const TICK: Duration = Duration::from_secs(1);

/// Runs longer than this are one kind for telemetry: they are counted without waiting for the end.
const LONG: Duration = Duration::from_secs(120);

impl RunPanel {
    /// The run with this serial number ends without the user's word: its agent asked, or its time is
    /// over. One that is ending already keeps who asked first.
    pub(crate) fn stop_by(&mut self, serial: u64, by: StoppedBy, cx: &mut Context<Self>) {
        let run = self.tabs.iter().find(|tab| tab.serial == serial);
        let Some(id) = run
            .filter(|tab| tab.is_active() && tab.stopped_at.is_none())
            .map(|tab| tab.id)
        else {
            return;
        };
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.stopped_by = by;
        }
        self.stop(id, cx)
    }

    /// The run with this serial number is stopped once it has gone on for so long.
    pub(crate) fn limit(&mut self, serial: u64, time: Duration, cx: &mut Context<Self>) {
        let run = self.tabs.iter().find(|tab| tab.serial == serial);
        let Some(id) = run.map(|tab| tab.id) else {
            return;
        };
        let timeout = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            this.update(cx, |this, cx| this.stop_by(serial, StoppedBy::Timeout, cx))
                .ok();
        });
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.timeout = Some(timeout);
        }
    }

    /// Asks the run `id` to end, as ^C does; asked again, a program ends at once. Its output stays.
    pub(crate) fn stop(&mut self, id: u64, cx: &mut Context<Self>) {
        self.ask_to_stop(id, None, cx);
    }

    /// Runs the whole of it once more, after what still runs has ended.
    pub(crate) fn restart(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(id) else {
            return;
        };
        let request = tab.request.with_only(Vec::new());
        match tab.is_active() {
            true => self.ask_to_stop(id, Some(request), cx),
            false => cx.emit(RunPanelEvent::Run(Box::new(request))),
        }
    }

    /// Asks the run `id` to end; `again` — what is run in its tab after that.
    pub(in crate::run::ui::panel) fn ask_to_stop(
        &mut self,
        id: u64,
        again: Option<RunRequest>,
        cx: &mut Context<Self>,
    ) {
        let asked = self.tabs.ask_to_stop(id, again);
        if asked == 0 {
            return;
        }
        let begun = self.starting.remove(&id).is_none();
        match self.bodies.get(&id).filter(|_| begun) {
            Some(body) if asked > 1 && body.tests.is_none() => body.view.read(cx).kill(),
            Some(body) => body.stop(cx),
            None => self.end(id, RunState::Exited { code: None }, cx),
        }
        cx.notify();
    }

    /// The clock goes while something runs.
    pub(in crate::run::ui::panel) fn tick(&mut self, cx: &mut Context<Self>) {
        self.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |this, cx| this.second_passed(cx));
                if !going.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Whether anything still runs.
    fn second_passed(&mut self, cx: &mut Context<Self>) -> bool {
        let mut long = Vec::new();
        for tab in self.tabs.iter().filter(|tab| tab.is_active()) {
            if tab.time() >= LONG && !tab.counted {
                long.push(tab.id);
            }
            let late = tab.stopped_at.is_some_and(|at| at.elapsed() > GRACE);
            if (tab.again.is_some() || tab.stopped_by != StoppedBy::Person)
                && late
                && let Some(body) = self.bodies.get(&tab.id)
                && body.tests.is_none()
            {
                body.view.read(cx).kill();
            }
        }
        for id in long {
            self.count_run(id);
        }
        cx.notify();
        self.tabs.any_active()
    }

    /// One event for a run, with how long it took: once it has ended, or has gone on for so long
    /// that its end adds nothing.
    pub(in crate::run::ui::panel) fn count_run(&mut self, id: u64) {
        let Some(tab) = self.tabs.get_mut(id) else {
            return;
        };
        // One that didn't start isn't a run.
        if std::mem::replace(&mut tab.counted, true) || matches!(tab.state, RunState::Failed { .. })
        {
            return;
        }
        let kind = match (tab.is_test(), tab.request.by) {
            (true, StartedBy::Person) => Metric::TestRunHuman,
            (true, StartedBy::Agent(_)) => Metric::TestRunAgent,
            (false, StartedBy::Person) => Metric::RunLaunchHuman,
            (false, StartedBy::Agent(_)) => Metric::RunLaunchAgent,
        };
        let value = match tab.time().as_secs() {
            0 => EventValue::RunLt1s,
            1..=4 => EventValue::Run1To5s,
            5..=29 => EventValue::Run5To30s,
            30..=119 => EventValue::Run30sTo2m,
            _ => EventValue::RunGt2m,
        };
        telemetry::record_value(kind, value);
    }
}
