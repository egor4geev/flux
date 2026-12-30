//! The output of tests on the panel's screen: of the whole run, or of the test chosen in the list.

use flux_run::TestStatus;
use gpui::{Context, Focusable, Window};

use crate::run::ui::panel::RunPanel;
use crate::terminal::actions::ScrollToTop;

impl RunPanel {
    /// Writes to the screen what isn't there yet: the lines that came, or another test's output
    /// from its beginning. A tab out of sight waits until it is in front.
    pub(in crate::run::ui::panel) fn write_output(&mut self, id: u64, cx: &mut Context<Self>) {
        self.changes += 1;
        let Some(tab) = self.tabs.active().filter(|tab| tab.id == id) else {
            return;
        };
        let (Some(run), Some(body)) = (&tab.tests, self.bodies.get_mut(&id)) else {
            return;
        };
        if body.tests.is_none() {
            return;
        }
        let output = match &tab.shown {
            None => Some(run.output()),
            Some(test) => run.test_output(test),
        };
        let (shown, end) = &body.written;
        let another = *shown != tab.shown;
        let new = match output {
            _ if another => None,
            Some(output) => output.since(*end),
            // The test hasn't printed anything.
            None => Some(""),
        };
        match new {
            Some("") => {}
            Some(new) => body.view.read(cx).feed(new),
            None => body.view.update(cx, |view, cx| {
                view.reset(cx);
                view.feed(output.map_or("", |output| output.text()));
            }),
        }
        if another {
            // A test that has ended is read from its beginning; what goes on, from its end.
            let status = tab.shown.as_ref().and_then(|test| run.status(test));
            self.to_top = status.is_some_and(|status| status != TestStatus::Running);
        }
        body.written = (tab.shown.clone(), output.map_or(0, |output| output.end()));
    }

    /// Takes the screen to the beginning of the output it was given. The screen has to have been
    /// drawn to hear it: a screen that comes into sight with this frame hears it after the frame.
    pub(in crate::run::ui::panel) fn go_to_top(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = self
            .tabs
            .active()
            .and_then(|tab| self.bodies.get(&tab.id))
            .filter(|body| self.to_top && self.drawn == Some(body.view.entity_id()));
        let Some(body) = body else {
            return;
        };
        let focus = body.view.focus_handle(cx);
        self.to_top = false;
        window.defer(cx, move |window, cx| {
            // Asked once, the screen glides there from the end; asked again on its way, it is there
            // at once.
            focus.dispatch_action(&ScrollToTop, window, cx);
            focus.dispatch_action(&ScrollToTop, window, cx);
        });
    }
}
