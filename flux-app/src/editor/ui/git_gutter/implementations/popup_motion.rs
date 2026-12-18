use std::time::Instant;

use gpui::Window;

use crate::base::motion::{self, Leaving};
use crate::editor::ui::git_gutter::PopupMotion;

impl<T> Default for PopupMotion<T> {
    fn default() -> Self {
        Self {
            shown: None,
            leaving: None,
            swapped: None,
            moved: None,
        }
    }
}

impl<T: Clone> PopupMotion<T> {
    /// This frame draws `now` about `y` (`None` — no popup); `same` tells one thing shown from
    /// another. Returns what is leaving and how far it has come (0 → 1), asking for frames while
    /// it leaves.
    pub(crate) fn frame(
        &mut self,
        now: Option<(&T, f32)>,
        same: impl Fn(&T, &T) -> bool,
        window: &Window,
    ) -> Option<(T, f32)> {
        let on = motion::enabled();
        match (self.shown.take(), now) {
            (Some((before, _)), None) => self.leaving = on.then(|| Leaving::new(before)),
            (Some((before, from)), Some((now, to))) if on => {
                if !same(&before, now) {
                    self.swapped = Some(Instant::now());
                }
                if from != to {
                    // From where it is on its way; a long way glides only its last screen.
                    let limit = f32::from(window.viewport_size().height);
                    let offset = (from + self.offset_now() - to).clamp(-limit, limit);
                    self.moved = Some((Instant::now(), offset));
                }
            }
            _ => {}
        }
        self.shown = now.map(|(value, y)| (value.clone(), y));
        if self.leaving.as_ref().is_some_and(Leaving::done) {
            self.leaving = None;
        }
        let leaving = self.leaving.as_ref()?;
        Some((leaving.value.clone(), leaving.progress(window)))
    }

    /// How far the content shown now has faded in, 0 → 1, asking for frames while it does.
    pub(crate) fn content(&self, window: &Window) -> f32 {
        self.swapped
            .map_or(1., |since| motion::animate(since, motion::FADE, window))
    }

    /// What to add to the popup's y on its way to its place (0 there), asking for frames while it
    /// glides.
    pub(crate) fn offset(&self, window: &Window) -> f32 {
        self.moved.map_or(0., |(since, offset)| {
            offset * (1. - motion::animate(since, motion::SMOOTH, window))
        })
    }

    fn offset_now(&self) -> f32 {
        self.moved.map_or(0., |(since, offset)| {
            offset * (1. - motion::progress(since, motion::SMOOTH))
        })
    }
}
