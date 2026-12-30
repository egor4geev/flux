//! The output of tests on the panel's screen: of the whole run, or of the test chosen in the list.

use gpui::Context;

use crate::run::ui::panel::RunPanel;

impl RunPanel {
    /// Writes to the screen what isn't there yet: the lines that came, or another test's output
    /// from its beginning. A tab out of sight waits until it is in front.
    pub(in crate::run::ui::panel) fn write_output(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.active().filter(|tab| tab.id == id) else {
            return;
        };
        let (Some(run), Some(body)) = (&tab.tests, self.bodies.get_mut(&id)) else {
            return;
        };
        if body.launch.is_none() {
            return;
        }
        let output = match &tab.shown {
            None => Some(run.output()),
            Some(test) => run.test_output(test),
        };
        let (shown, end) = &body.written;
        let new = match output {
            _ if *shown != tab.shown => None,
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
        body.written = (tab.shown.clone(), output.map_or(0, |output| output.end()));
    }
}
