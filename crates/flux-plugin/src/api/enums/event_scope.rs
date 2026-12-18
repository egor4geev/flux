//! Which flows may receive an emitted event (API 0.9, `event-scope`).

/// Which flows may receive an emitted event (API 0.9, `event-scope`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EventScope {
    /// Every flow listening to the trigger (`emit`).
    #[default]
    Open,
    /// Only flows whose trigger filter names the event's target.
    Bound,
    /// As [`EventScope::Bound`], and the run is private.
    Private,
}
