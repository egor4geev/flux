/// Why `secrets.bin` can't be read.
pub(in crate::services::secrets) enum Unreadable {
    /// Another key, damaged, not the secrets at all: put aside.
    Damaged(String),
    /// Saved by a newer Flux, or the key can't be read now: left as it is.
    Error(String),
}
