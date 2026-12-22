//! A card's width and how long it stays.

use std::time::Duration;

/// Width of a card.
pub const WIDTH: f32 = 360.;

/// How long a card without actions stays, and one with actions.
pub const SHORT: Duration = Duration::from_secs(6);

pub const LONG: Duration = Duration::from_secs(14);
