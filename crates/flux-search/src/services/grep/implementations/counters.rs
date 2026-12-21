use std::sync::atomic::Ordering;

use crate::services::grep::{Counters, FoundLine, GrepSummary, LineMatch};

impl Counters {
    /// Counts a file's matches against the overall limit. A file that doesn't fit entirely is
    /// truncated; `None` means there is nothing to return.
    pub(in crate::services::grep) fn take(
        &self,
        lines: Vec<FoundLine>,
        max_matches: usize,
    ) -> Option<Vec<LineMatch>> {
        let count: usize = lines.iter().map(|line| line.count).sum();
        if count == 0 {
            return None;
        }
        let before = self.matches.fetch_add(count, Ordering::Relaxed);
        let mut left = max_matches.saturating_sub(before);
        if left < count {
            self.truncated.store(true, Ordering::Relaxed);
        }
        let mut taken = Vec::new();
        for FoundLine { mut line, count } in lines {
            if left == 0 {
                break;
            }
            if count > left {
                line.ranges.truncate(left);
            }
            left = left.saturating_sub(count);
            taken.push(line);
        }
        (!taken.is_empty()).then_some(taken)
    }

    pub(in crate::services::grep) fn summary(self, max_matches: usize) -> GrepSummary {
        GrepSummary {
            files_searched: self.files_searched.into_inner(),
            files_matched: self.files_matched.into_inner(),
            matches: self.matches.into_inner().min(max_matches),
            truncated: self.truncated.into_inner(),
            cancelled: self.cancelled.into_inner(),
        }
    }
}
