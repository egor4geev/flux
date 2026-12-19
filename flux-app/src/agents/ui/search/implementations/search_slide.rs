use std::rc::Rc;
use std::time::Instant;

use crate::agents::ui::search::SearchSlide;
use crate::base::motion;

impl Default for SearchSlide {
    fn default() -> Self {
        Self {
            reveal: (0., 0., Instant::now()),
            height: Rc::default(),
            closed: None,
        }
    }
}

impl SearchSlide {
    /// How far the slide has come (0 → 1) and how much of the bar shows.
    pub(in crate::agents::ui::search) fn revealed(&self) -> (f32, f32) {
        let (from, to, since) = self.reveal;
        let (t, _) = motion::SMOOTH.at(since.elapsed());
        (t, motion::lerp(from, to, t))
    }

    /// The bar opens or closes: it slides from where it is.
    pub(in crate::agents::ui::search) fn slide(&mut self, open: bool) {
        let (_, shown) = self.revealed();
        self.reveal = (shown, if open { 1. } else { 0. }, Instant::now());
    }
}
