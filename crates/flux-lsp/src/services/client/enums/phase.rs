#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::services::client) enum Phase {
    /// `initialize` sent, no answer yet.
    Starting,
    Ready,
    /// `shutdown` sent or the handles are gone: no new requests.
    Stopping,
    Exited,
}
