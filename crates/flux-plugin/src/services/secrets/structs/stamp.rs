use std::time::SystemTime;

/// A version of `secrets.bin`: every write makes a new file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::services::secrets) struct Stamp {
    pub(in crate::services::secrets) len: u64,
    pub(in crate::services::secrets) modified: Option<SystemTime>,
    pub(in crate::services::secrets) inode: u64,
}
