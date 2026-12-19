use crate::services::secrets::{Secrets, Stamp};

#[derive(Default)]
pub(in crate::services::secrets) struct Cached {
    /// Which `secrets.bin` they are; none when there is none.
    pub(in crate::services::secrets) stamp: Option<Stamp>,
    pub(in crate::services::secrets) secrets: Secrets,
}
