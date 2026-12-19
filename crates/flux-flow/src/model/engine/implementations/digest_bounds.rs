//! The manual digest's size bound: the oldest entry leaves when a new one arrives at the cap.

use crate::queue::DigestEntry;

pub(in crate::model::engine) fn push_digest_bounded(
    list: &mut Vec<DigestEntry>,
    entry: DigestEntry,
    max: usize,
) {
    let cap = max.max(1);
    while list.len() >= cap {
        list.remove(0);
    }
    list.push(entry);
}
