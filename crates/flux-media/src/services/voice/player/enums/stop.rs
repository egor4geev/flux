/// Why a playing thread stopped.
pub(in crate::services::voice::player) enum Stop {
    /// Paused, dropped, or a newer thread plays.
    Told,
    /// Played to the end.
    Ended,
}
