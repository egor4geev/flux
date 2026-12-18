use std::sync::atomic::{AtomicU64, Ordering};

use flux_agent::EntryId;

use crate::agents::services::hub::Watched;

/// The numbers of Claude's messages and step groups for the plugins: one counter for the app, so a
/// session resumed in a new entity (whose entries count from 1 again) never repeats one.
static NEXT_NUMBER: AtomicU64 = AtomicU64::new(1);

impl Watched {
    /// The plugins' number of an entry: the same each time.
    pub(in crate::agents::services::hub) fn number(&mut self, entry: EntryId) -> u64 {
        *self
            .numbers
            .entry(entry)
            .or_insert_with(|| NEXT_NUMBER.fetch_add(1, Ordering::Relaxed))
    }
}
