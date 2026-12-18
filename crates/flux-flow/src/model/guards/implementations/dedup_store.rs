use crate::model::guards::DedupStore;

/// Maximum number of recent event IDs kept in the deduplication ring.
pub const MAX_DEDUP_ENTRIES: usize = 10_000;

/// Retention horizon for deduplication IDs (14 days, matching the run log).
pub const DEDUP_RETENTION_SECS: u64 = 14 * 24 * 3600;

impl DedupStore {
    pub fn contains(&self, event_id: &str) -> bool {
        self.entries.iter().any(|(id, _)| id == event_id)
    }

    /// Records `event_id` at `now_unix`. Returns `false` if it was already seen.
    pub fn record(&mut self, event_id: String, now_unix: u64) -> bool {
        self.prune(now_unix);
        if self.contains(&event_id) {
            return false;
        }
        if self.entries.len() >= MAX_DEDUP_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back((event_id, now_unix));
        true
    }

    pub fn prune(&mut self, now_unix: u64) {
        let cutoff = now_unix.saturating_sub(DEDUP_RETENTION_SECS);
        while self.entries.front().is_some_and(|(_, ts)| *ts < cutoff) {
            self.entries.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_store_prunes_old_and_rejects_duplicates() {
        let mut dedup = DedupStore::default();
        assert!(dedup.record("ev-1".into(), 100));
        assert!(!dedup.record("ev-1".into(), 105));
        assert!(dedup.contains("ev-1"));

        // 15 days later -> ev-1 pruned and can be accepted again if ever reused.
        let future = 100 + DEDUP_RETENTION_SECS + 10;
        dedup.prune(future);
        assert!(!dedup.contains("ev-1"));
    }
}
