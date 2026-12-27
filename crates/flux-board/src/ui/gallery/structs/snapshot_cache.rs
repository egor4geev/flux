use std::collections::{HashMap, HashSet, VecDeque};

use crate::api::gallery::SnapshotRequest;
use crate::ui::gallery::enums::snapshot_entry::SnapshotEntry;
use crate::ui::gallery::structs::snapshot_cache_key::SnapshotCacheKey;

/// Bounded LRU cache of decoded board snapshots with in-flight deduplication, visible-set pinning
/// (so visible cards never thrash when more than 64 fit on screen), and a lazy queue.
#[derive(Default)]
pub(in crate::ui::gallery) struct SnapshotCache {
    pub entries: HashMap<SnapshotCacheKey, SnapshotEntry>,
    pub lru: VecDeque<SnapshotCacheKey>,
    pub in_flight: HashSet<SnapshotCacheKey>,
    pub pending: VecDeque<(SnapshotCacheKey, SnapshotRequest)>,
    pub active_keys: HashSet<SnapshotCacheKey>,
    pub prev_active_keys: HashSet<SnapshotCacheKey>,
}
