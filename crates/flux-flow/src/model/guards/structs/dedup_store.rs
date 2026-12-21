use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Bounded, persisted deduplication set of processed `event_id`s.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DedupStore {
    pub(in crate::model::guards) entries: VecDeque<(String, u64)>,
}
