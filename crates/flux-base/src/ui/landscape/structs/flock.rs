use std::time::Duration;

use gpui::{Hsla, Task};

/// Three birds over the far ridge, drifting slowly from side to side. They hold still — with no
/// frames drawn — unless [`moving`](Self::moving).
pub(in crate::ui::landscape) struct Flock {
    pub color: Hsla,
    /// The left edge and the top of the flock, in shares of the landscape.
    pub place: (f32, f32),
    /// The window is active and the user, the system and the time of day let the birds fly.
    pub moving: bool,
    /// How long they have flown, pauses not counted.
    pub flown: Duration,
    /// Moves them while they fly.
    pub ticks: Option<Task<()>>,
}
