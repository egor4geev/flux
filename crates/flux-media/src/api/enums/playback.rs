/// Where a player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Playing,
    /// Paused: by the app, or by another sound that took over.
    Paused,
    /// Played to the end (a looped one never is).
    Ended,
}
