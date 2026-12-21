use std::collections::HashSet;

/// What one cache holds, counted as its owners are walked: each picture once, however many of
/// its places share it.
#[derive(Default)]
pub struct Tally {
    pub(in crate::model::image_memory) seen: HashSet<usize>,
    pub(in crate::model::image_memory) images: usize,
    pub(in crate::model::image_memory) bytes: u64,
}
