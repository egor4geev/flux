//! The country check (Flux's region guard, ADR-041).

/// The country check (Flux's region guard, ADR-041).
#[derive(Debug, Clone, PartialEq)]
pub enum RegionState {
    /// Allowed: the country is allowed, or the check is off.
    Allowed,
    /// The check runs: nothing new starts meanwhile.
    Checking,
    /// Blocked: the country (its ISO code; empty — it couldn't be told) and the sentence
    /// Flux shows the user.
    Blocked { country: String, message: String },
}
