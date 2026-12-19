use crate::base::model::region_guard::{Check, Failure};

/// What the guard says about an agent now.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// The check is off (or the agent is disabled): requests go freely.
    Off,
    /// No answer yet: Flux just started, the network changed, or the user asked again after a
    /// block. Nothing new starts meanwhile.
    Checking,
    /// The country isn't on this agent's blocked list.
    Allowed(Check),
    /// The country is on this agent's blocked list.
    Blocked(Check),
    /// The country couldn't be told: blocked as well (the author's rule).
    Unknown(Failure),
}
