//! What happens to the computer: the screen locked, sleep, wake, the power source.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    ScreenLocked,
    ScreenUnlocked,
    /// The computer goes to sleep: Flux holds it about two seconds, so the plugin's request goes.
    WillSleep,
    DidWake,
    /// The power source changed: the adapter (true) or the battery.
    Power(bool),
}
