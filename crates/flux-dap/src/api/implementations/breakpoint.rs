use crate::api::{Breakpoint, BreakpointKind};

impl Breakpoint {
    /// What it looks like: a message makes it a logpoint, whatever else it has.
    pub fn kind(&self) -> BreakpointKind {
        let details = &self.details;
        if details.message.is_some() {
            BreakpointKind::Logpoint
        } else if details.condition.is_some() || details.hits.is_some() {
            BreakpointKind::Conditional
        } else {
            BreakpointKind::Plain
        }
    }
}
