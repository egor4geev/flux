use std::time::{Duration, Instant};

use gpui::{Styled, Window, px};

use crate::base::model::motion::{SMOOTH, enabled, lerp, progress, running, stagger};
use crate::base::services::motion::slow_motion;
use crate::base::ui::motion::{Disclosure, Turn, Unfold, animate};

// --- lists ---

/// How far the rows of a folder drop into place as they unfold.
pub const UNFOLD_DROP: f32 = 6.;

/// The rows of an unfolding folder come one after another, this far apart, at most
/// [`UNFOLD_CAP`] rows' worth.
const UNFOLD_STEP: Duration = Duration::from_millis(16);

const UNFOLD_CAP: usize = 12;

/// A folder read in the background unfolds when its rows come; later than this, they just appear.
const UNFOLD_WAIT: Duration = Duration::from_millis(1500);

impl<K> Default for Disclosure<K> {
    fn default() -> Self {
        Self {
            turns: Vec::new(),
            unfold: None,
        }
    }
}

impl<K: PartialEq + Clone> Disclosure<K> {
    /// The user opened (`open`) or closed the folder `key`: its chevron turns from where it is now;
    /// an opened folder's rows unfold once the rows show them ([`Disclosure::rows_changed`]).
    pub fn toggled(&mut self, key: K, open: bool) {
        if !enabled() {
            self.turns.clear();
            self.unfold = None;
            return;
        }
        let from = self.openness(&key, !open);
        self.turns
            .retain(|turn| turn.key != key && running(turn.since, SMOOTH));
        let now = Instant::now();
        self.turns.push(Turn {
            key: key.clone(),
            since: now,
            from,
        });
        if open {
            self.unfold = Some(Unfold {
                key,
                opened: now,
                rows: None,
            });
        } else if self.unfold.as_ref().is_some_and(|unfold| unfold.key == key) {
            self.unfold = None;
        }
    }

    /// The rows were rebuilt: `children` says where the rows under a folder are now (indices into
    /// the rows; empty while it shows none — still being read), `None` when it is closed or gone.
    pub fn rows_changed(&mut self, children: impl FnOnce(&K) -> Option<std::ops::Range<usize>>) {
        self.turns.retain(|turn| running(turn.since, SMOOTH));
        let Some(unfold) = &mut self.unfold else {
            return;
        };
        let waiting = unfold.opened.elapsed() < UNFOLD_WAIT.mul_f32(slow_motion());
        match (children(&unfold.key), &mut unfold.rows) {
            (Some(range), Some((_, rows))) if !range.is_empty() => *rows = range,
            (Some(range), None) if !range.is_empty() && waiting => {
                unfold.rows = Some((Instant::now(), range))
            }
            (Some(_), None) if waiting => {}
            _ => self.unfold = None,
        }
        if let Some(Unfold {
            rows: Some((since, range)),
            ..
        }) = &self.unfold
            && !running(
                *since + stagger(range.len(), UNFOLD_STEP, UNFOLD_CAP),
                SMOOTH,
            )
        {
            self.unfold = None;
        }
    }

    /// How open the chevron of folder `key` is, 0 → 1 (`open` is the folder's state), asking for
    /// the next frame while it turns.
    pub fn chevron(&self, key: &K, open: bool, window: &Window) -> f32 {
        let target = if open { 1. } else { 0. };
        match self.turns.iter().find(|turn| turn.key == *key) {
            Some(turn) => lerp(turn.from, target, animate(turn.since, SMOOTH, window)),
            None => target,
        }
    }

    /// How far the row at `index` has unfolded, 0 → 1 (1 for the rows that don't unfold), asking
    /// for the next frame while it does — style the row with [`unfold_style`].
    pub fn unfold(&self, index: usize, window: &Window) -> f32 {
        match &self.unfold {
            Some(Unfold {
                rows: Some((since, range)),
                ..
            }) if range.contains(&index) => {
                let delay = stagger(index - range.start, UNFOLD_STEP, UNFOLD_CAP);
                animate(*since + delay.mul_f32(slow_motion()), SMOOTH, window)
            }
            _ => 1.,
        }
    }

    /// The chevron's openness now, without asking for frames (the start of a new turn).
    fn openness(&self, key: &K, open: bool) -> f32 {
        let target = if open { 1. } else { 0. };
        match self.turns.iter().find(|turn| turn.key == *key) {
            Some(turn) => lerp(turn.from, target, progress(turn.since, SMOOTH)),
            None => target,
        }
    }
}

/// A row at `value` of its unfolding (0 → 1, [`Disclosure::unfold`]): fading in quickly and
/// dropping into place. In place, the row is left as it is.
pub fn unfold_style<E: Styled>(element: E, value: f32) -> E {
    if value >= 1. {
        return element;
    }
    element
        .opacity((value * 1.6).min(1.))
        .transform_translate(px(0.), px(-UNFOLD_DROP * (1. - value)))
}
