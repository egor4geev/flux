/// What a store does with one of its plugins when the plugins changed elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::plugins::model::store) enum Follow {
    Keep,
    /// Turned on elsewhere, or a new version of a running one: (re)start it.
    Start,
    /// Turned off elsewhere: stop it, its tool windows and status items go.
    TurnOff,
}
