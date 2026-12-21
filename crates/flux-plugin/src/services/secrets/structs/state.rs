use crate::services::secrets::Cached;

#[derive(Default)]
pub(in crate::services::secrets) struct State {
    /// The secrets as last read or written.
    pub(in crate::services::secrets) cache: Option<Cached>,
}
