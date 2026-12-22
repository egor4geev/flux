//! The computer, as remote work needs it.

/// The computer, as remote work needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemState {
    pub screen_locked: bool,
    /// On the power adapter (a desktop is always).
    pub on_power: bool,
}
