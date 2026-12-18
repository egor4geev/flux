use std::collections::HashSet;

/// What one cache holds, counted as its owners are walked: each picture once, however many of
/// its places share it.
#[derive(Default)]
pub(crate) struct Tally {
    pub(in crate::media::model::image_memory) seen: HashSet<usize>,
    pub(in crate::media::model::image_memory) images: usize,
    pub(in crate::media::model::image_memory) bytes: u64,
}
