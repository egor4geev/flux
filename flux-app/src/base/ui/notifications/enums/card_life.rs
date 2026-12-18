use std::time::Duration;

/// How long a card stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardLife {
    /// Closes by itself after this long.
    Timed(Duration),
    /// Stays until closed (or until its notification changes its life).
    Sticky,
}
