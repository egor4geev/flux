use std::hash::Hash;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::plugins::services::images) enum Key {
    /// A file at a size, in device pixels (the longer side rounded up to [`SIZE_STEP`](crate::plugins::services::images::implementations::cache::SIZE_STEP), the
    /// other keeping the box's proportions).
    File {
        path: PathBuf,
        width: u32,
        height: u32,
    },
    /// A message's preview, by the hash of its bytes, cut to proportions (out of [`ASPECT_BASE`](crate::plugins::services::images::implementations::cache::ASPECT_BASE)).
    Preview(u64, u32, u32),
}
