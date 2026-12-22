/// A failed read: `offline` — no network, the server wasn't found, a timeout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub offline: bool,
    pub message: String,
}
