use std::time::Duration;

use crate::base::api::Easing;

// --- Curves ---

/// How a value moves over time: a spring (as SwiftUI's — its response, the time of one swing, and
/// its damping, 1.0 without overshoot) or an easing over a duration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Spring { response: f32, damping: f32 },
    Ease { duration: Duration, easing: Easing },
}
