use std::io;
use std::sync::atomic::Ordering;

use grep_matcher::Matcher;
use grep_searcher::{Searcher, Sink, SinkMatch};

use crate::services::grep::{Collector, FoundLine, line_match, trim_line_terminator};

impl Sink for Collector<'_> {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, io::Error> {
        if self.cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let bytes = trim_line_terminator(found.bytes());
        let mut matches = Vec::new();
        let _ = self.matcher.find_iter(bytes, |m| {
            if !m.is_empty() {
                matches.push(m.start()..m.end());
            }
            true
        });
        // The line "matched" only via an empty match (`^`, `a*`): skip it.
        if matches.is_empty() {
            return Ok(true);
        }
        let line = found.line_number().map_or(0, |n| n.saturating_sub(1)) as usize;
        let count = matches.len();
        self.lines.push(FoundLine {
            line: line_match(line, bytes, &matches, self.max_line_chars),
            count,
        });
        Ok(true)
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> Result<bool, io::Error> {
        self.binary = true;
        Ok(false)
    }
}
