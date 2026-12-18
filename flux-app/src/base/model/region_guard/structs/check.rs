use std::time::Instant;

use flux_agent::region::Location;

/// An answer of the check.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub location: Location,
    pub at: Instant,
}
