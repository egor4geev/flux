use crate::api::{ApprovalFact, ToolApproval};

impl ToolApproval {
    /// Something of the user's or of another chat would stop: that is asked about whatever was
    /// allowed before.
    pub fn stops_something(&self) -> bool {
        self.facts
            .iter()
            .any(|(fact, _)| *fact == ApprovalFact::Stops)
    }
}
