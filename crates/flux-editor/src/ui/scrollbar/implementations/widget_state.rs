use std::time::Instant;

use crate::ui::scrollbar::{Look, WidgetState};

impl WidgetState {
    /// This frame shows `look` (`None` — no widget): since when it does. What it showed before
    /// starts leaving.
    pub(in crate::ui::scrollbar) fn show(&mut self, look: Option<Look>) -> Instant {
        let now = Instant::now();
        if self
            .leaving
            .as_ref()
            .is_some_and(flux_base::motion::Leaving::done)
        {
            self.leaving = None;
        }
        match self.shown {
            Some((shown, since)) if Some(shown) == look => return since,
            Some((shown, _)) if flux_base::motion::enabled() => {
                self.leaving = Some(flux_base::motion::Leaving::new(shown));
            }
            _ => {}
        }
        self.shown = look.map(|look| (look, now));
        now
    }
}
