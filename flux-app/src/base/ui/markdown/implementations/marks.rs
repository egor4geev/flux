use std::ops::Range;

use gpui::TextRun;

use crate::base::model::markdown::occurrences;
use crate::base::ui::markdown::Marks;

impl Marks {
    /// `runs` (covering `text`) with the matches in `text` on their backgrounds.
    pub fn mark(&self, text: &str, runs: Vec<TextRun>) -> Vec<TextRun> {
        let found = occurrences(text, &self.needle);
        if found.is_empty() {
            return runs;
        }
        let mut marked = Vec::with_capacity(runs.len() + found.len() * 2);
        let mut start = 0;
        let mut next = 0;
        for run in runs {
            let end = start + run.len;
            let mut at = start;
            while at < end {
                // The match touching `at`, if any; else the plain stretch up to the next one.
                while next < found.len() && found[next].end <= at {
                    next += 1;
                    self.count.set(self.count.get() + 1);
                }
                let (until, background) = match found.get(next) {
                    Some(range) if range.start <= at => {
                        let index = self.count.get();
                        let color = if self.active == Some(index) {
                            self.active_color
                        } else {
                            self.color
                        };
                        (range.end.min(end), Some(color))
                    }
                    Some(range) => (range.start.min(end), run.background_color),
                    None => (end, run.background_color),
                };
                marked.push(TextRun {
                    len: until - at,
                    background_color: background,
                    ..run.clone()
                });
                at = until;
            }
            start = end;
        }
        while next < found.len() {
            next += 1;
            self.count.set(self.count.get() + 1);
        }
        marked
    }
}

impl Marks {
    /// The matches in `text` as highlights over the text's own style (a line drawn without runs).
    pub fn highlights(&self, text: &str) -> Vec<(Range<usize>, gpui::HighlightStyle)> {
        occurrences(text, &self.needle)
            .into_iter()
            .map(|range| {
                let index = self.count.get();
                self.count.set(index + 1);
                let color = if self.active == Some(index) {
                    self.active_color
                } else {
                    self.color
                };
                (
                    range,
                    gpui::HighlightStyle {
                        background_color: Some(color),
                        ..Default::default()
                    },
                )
            })
            .collect()
    }
}
