use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flux_fs::tree::Row;
use gpui::Window;

use crate::base::motion;
use crate::project::model::file_tree::{reflow, renamed_on_disk, renamed_to};
use crate::project::ui::file_tree::{Gone, Reflow};

impl Reflow {
    /// The rows went from `old` to `new`: what moved glides from where it is drawn now (at most
    /// `reach` rows away — a row from farther comes in from just past the edge), what is new
    /// unfolds, what went fades. A renamed row (`renamed`: the panel's own renames and moves, each
    /// `(from, to)`, and [`renamed_on_disk`]) is the same row under its new path: it glides to its
    /// sorted place, with the rows inside a renamed directory. Only rows in `near` (indices of
    /// `new`) get the motion: the rest are out of sight.
    pub(in crate::project::ui::file_tree) fn rows_changed(
        &mut self,
        old: &[Row],
        new: &[Row],
        renamed: &[(PathBuf, PathBuf)],
        near: Range<usize>,
        reach: f32,
    ) {
        self.settle();
        if !motion::enabled() {
            *self = Self::default();
            return;
        }
        let renamed = [renamed, &renamed_on_disk(old, new)].concat();
        // Each old row's path among the new rows.
        let was: Vec<Cow<Path>> = old
            .iter()
            .map(|row| renamed_to(&row.path, &renamed))
            .collect();
        let was: Vec<&Path> = was.iter().map(AsRef::as_ref).collect();
        let is: Vec<&Path> = new.iter().map(|row| row.path.as_path()).collect();
        if was.is_empty() || was == is {
            return;
        }
        let after: HashMap<&Path, usize> = is
            .iter()
            .enumerate()
            .map(|(index, path)| (*path, index))
            .collect();
        let remap = |index: usize| after.get(was[index]).copied();
        // The rows that went before follow their rows to where they are now.
        self.went.retain_mut(|gone| {
            let anchor = gone.anchor.map(remap);
            gone.next = gone.next.and_then(remap);
            gone.anchor = anchor.flatten();
            anchor.is_none_or(|anchor| anchor.is_some())
        });
        let (moved, came, went) = reflow(&was, &is, &after, &near);
        let now = Instant::now();
        // Where the rows that went are drawn, before anything else moves.
        let went = went
            .into_iter()
            .map(|(index, above, next)| {
                let anchor_top =
                    above.map_or(-1., |above| above as f32 + self.offset(&old[above].path));
                Gone {
                    row: old[index].clone(),
                    anchor: above.and_then(remap),
                    below: index as f32 + self.offset(&old[index].path) - anchor_top,
                    next: next.and_then(remap),
                    since: now,
                }
            })
            .collect::<Vec<_>>();
        // From where each row is drawn now: under its old path, if it was renamed.
        let moved = moved
            .into_iter()
            .map(|(index, was)| {
                let from = self.offset(&old[was].path) + was as f32 - index as f32;
                (new[index].path.clone(), from.clamp(-reach, reach))
            })
            .collect::<Vec<_>>();
        for (path, from) in moved {
            self.moved.insert(path, (from, now));
        }
        for index in came {
            self.came.insert(new[index].path.clone(), now);
        }
        self.went.extend(went);
    }

    /// Forgets the rows that have settled: once nothing moves, the list draws no more of them.
    pub(in crate::project::ui::file_tree) fn settle(&mut self) {
        let running = |since: &Instant| motion::running(*since, motion::SMOOTH);
        self.moved.retain(|_, (_, since)| running(since));
        self.came.retain(|_, since| running(since));
        self.went.retain(|gone| running(&gone.since));
    }

    /// How many rows off its place the row of `path` is drawn now (0: in place).
    pub(in crate::project::ui::file_tree) fn offset(&self, path: &Path) -> f32 {
        self.moved.get(path).map_or(0., |(from, since)| {
            from * (1. - motion::progress(*since, motion::SMOOTH))
        })
    }

    /// [`Reflow::offset`], asking for the next frame while the row glides.
    pub(in crate::project::ui::file_tree) fn glide(&self, path: &Path, window: &Window) -> f32 {
        self.moved.get(path).map_or(0., |(from, since)| {
            from * (1. - motion::animate(*since, motion::SMOOTH, window))
        })
    }

    /// How far the row of `path`, if it came, has unfolded, 0 → 1 (1: it didn't come), asking for
    /// the next frame while it unfolds.
    pub(in crate::project::ui::file_tree) fn unfold(&self, path: &Path, window: &Window) -> f32 {
        self.came
            .get(path)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window))
    }

    /// Rows move or fade out of the list's sight: the list has more to draw.
    pub(in crate::project::ui::file_tree) fn drawing(&self) -> bool {
        !self.moved.is_empty() || !self.went.is_empty()
    }

    /// The row of `path` came and is still unfolding.
    pub(in crate::project::ui::file_tree) fn unfolding(&self, path: &Path) -> bool {
        self.came
            .get(path)
            .is_some_and(|since| motion::running(*since, motion::SMOOTH))
    }
}
