/// Why automatic mailbox delivery for a session is currently paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseReason {
    /// The human user explicitly interrupted the session (Stop / Esc).
    StoppedByUser,
    /// Consecutive automated deliveries reached the configured exchange limit.
    ExchangeLimitReached,
}
