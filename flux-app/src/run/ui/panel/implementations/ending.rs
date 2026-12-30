//! A run whose tab is gone goes too: it is asked to end and has a few seconds for it, out of sight.
//! When Flux quits, it has a moment.

use std::time::Duration;

use gpui::{App, Global};

use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::{EndingRuns, RunBody, RunPanel};

/// A program that doesn't end when asked has this long.
pub(in crate::run::ui::panel) const GRACE: Duration = Duration::from_secs(3);

/// The same when Flux quits: gpui gives everything 100 ms then (`SHUTDOWN_TIMEOUT`).
const LAST_MOMENT: Duration = Duration::from_millis(50);

impl Global for EndingRuns {}

impl RunBody {
    /// Asks what runs here to end, as ^C does.
    pub(in crate::run::ui::panel) fn stop(&self, cx: &App) {
        match &self.tests {
            // They are ended a little later if they don't.
            Some((process, _)) => process.stop(),
            None => self.view.read(cx).stop(),
        }
    }

    /// What ends it at once.
    fn killer(&self, cx: &App) -> Box<dyn FnOnce()> {
        match &self.tests {
            Some((process, _)) => Box::new(process.killer()),
            None => Box::new(self.view.read(cx).killer()),
        }
    }
}

impl RunPanel {
    /// The tab `id` goes, and what runs there ends.
    pub(in crate::run::ui::panel) fn let_go(&mut self, id: u64, cx: &mut App) {
        let running = self.tabs.get(id).is_some_and(RunTab::is_active);
        self.tabs.close(id);
        self.starting.remove(&id);
        if let Some(body) = self.bodies.remove(&id).filter(|_| running) {
            end_out_of_sight(body, cx);
        }
    }

    /// All the tabs go: another project, or the window closes.
    pub(in crate::run::ui::panel) fn let_all_go(&mut self, cx: &mut App) {
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        for id in ids {
            self.let_go(id, cx);
        }
    }
}

fn end_out_of_sight(body: RunBody, cx: &mut App) {
    if !cx.has_global::<EndingRuns>() {
        cx.set_global(EndingRuns::default());
        cx.on_app_quit(|cx| {
            let ending = cx.global::<EndingRuns>().bodies.values();
            end_at_quit(ending.collect(), cx)
        })
        .detach();
    }
    body.stop(cx);
    let id = body.view.entity_id();
    cx.global_mut::<EndingRuns>().bodies.insert(id, body);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(GRACE).await;
        cx.update(|cx| {
            if let Some(body) = cx.global_mut::<EndingRuns>().bodies.remove(&id) {
                body.killer(cx)();
            }
        })
        .ok();
    })
    .detach();
}

/// Flux quits: what runs in `bodies` is asked to end, and ended a moment later. By then the app is
/// out of reach.
pub(in crate::run::ui::panel) fn end_at_quit(
    bodies: Vec<&RunBody>,
    cx: &App,
) -> impl Future<Output = ()> + use<> {
    let killers: Vec<_> = bodies
        .into_iter()
        .map(|body| {
            body.stop(cx);
            body.killer(cx)
        })
        .collect();
    let moment = cx.background_executor().timer(LAST_MOMENT);
    async move {
        if killers.is_empty() {
            return;
        }
        moment.await;
        for kill in killers {
            kill();
        }
    }
}
