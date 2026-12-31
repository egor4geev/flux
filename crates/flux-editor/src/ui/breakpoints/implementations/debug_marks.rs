use flux_core::{Rope, TextChange};

use crate::api::ExecutionMark;
use crate::model::breakpoints::{follow, rewritten};
use crate::ui::breakpoints::DebugMarks;

impl DebugMarks {
    /// The text became `new` after the change: a breakpoint, the line where the program stands and the
    /// watched one stay with their code, a value goes when its line is rewritten. Whether
    /// breakpoints or the watched line moved.
    pub(in crate::ui::breakpoints) fn follow(&mut self, change: &TextChange, new: &Rope) -> bool {
        // All at once: comparing the texts is most of the work.
        let marks = self.breakpoints.iter().flatten().map(|mark| mark.line);
        let single = [self.execution.map(|mark| mark.line), self.watched];
        let lines: Vec<usize> = marks
            .chain(single.into_iter().flatten())
            .chain(self.values.iter().map(|value| value.line))
            .collect();
        let old = &change.old_text;
        let mut places = follow(&lines, &change.changes, old, new).into_iter();
        let mut next = || places.next().flatten();

        let mut moved = false;
        if let Some(marks) = &mut self.breakpoints {
            marks.retain_mut(|mark| {
                let place = next();
                moved |= place != Some(mark.line);
                mark.line = place.unwrap_or(mark.line);
                place.is_some()
            });
            if moved {
                // Two lines joined: the upper one's stays.
                marks.sort_by_key(|mark| mark.line);
                marks.dedup_by_key(|mark| mark.line);
            }
        }
        if let Some(mark) = self.execution {
            self.execution = next().map(|line| ExecutionMark { line, ..mark });
        }
        if self.watched.is_some() {
            let place = next();
            moved |= place != self.watched;
            self.watched = place;
        }
        self.values.retain_mut(|value| match next() {
            Some(line) if !rewritten(old, value.line, new, line) => {
                value.line = line;
                true
            }
            _ => false,
        });
        self.values.sort_by_key(|value| value.line);
        self.values.dedup_by_key(|value| value.line);
        moved
    }
}
