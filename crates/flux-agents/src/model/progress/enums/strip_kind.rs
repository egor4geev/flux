/// Visual tone and urgency of the progress strip docked above the composer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StripKind {
    /// Active work in progress (accent tint, pulsing dot when animations are enabled).
    Busy,
    /// Waiting for a user decision or answer (warning tint, question icon).
    Wait,
    /// Failure or error state (error tint, warning icon).
    Bad,
    /// All steps finished (success tint, check icon, dismissible).
    Done,
    /// Calm / informational state (neutral tint, static dot).
    #[default]
    Calm,
}
