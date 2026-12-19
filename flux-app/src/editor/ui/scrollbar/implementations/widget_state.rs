use std::time::Instant;

use crate::editor::ui::scrollbar::{Look, WidgetState};

impl WidgetState {
    /// This frame shows `look` (`None` — no widget): since when it does. What it showed before
    /// starts leaving.
    pub(in crate::editor::ui::scrollbar) fn show(&mut self, look: Option<Look>) -> Instant {
        let now = Instant::now();
        if self
            .leaving
            .as_ref()
            .is_some_and(crate::base::motion::Leaving::done)
        {
            self.leaving = None;
        }
        match self.shown {
            Some((shown, since)) if Some(shown) == look => return since,
            Some((shown, _)) if crate::base::motion::enabled() => {
                self.leaving = Some(crate::base::motion::Leaving::new(shown));
            }
            _ => {}
        }
        self.shown = look.map(|look| (look, now));
        now
    }
}
