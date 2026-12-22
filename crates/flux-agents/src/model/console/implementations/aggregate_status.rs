use crate::model::console::{AggregateStatus, SessionNode};

impl AggregateStatus {
    /// Folds one session node's live status flags into this aggregate.
    pub(in crate::model::console) fn absorb_node(&mut self, node: &SessionNode) {
        self.any_working |= node.is_working;
        self.any_waiting_permission |= node.waiting_permission;
        self.any_waiting_question |= node.waiting_question;
        self.any_unseen |= node.unseen;
    }

    /// Combines another aggregate's status flags into this one.
    pub(in crate::model::console) fn merge_flags(&mut self, other: &Self) {
        self.any_working |= other.any_working;
        self.any_waiting_permission |= other.any_waiting_permission;
        self.any_waiting_question |= other.any_waiting_question;
        self.any_unseen |= other.any_unseen;
    }

    /// Whether any status badge should bubble up when the container is collapsed.
    pub(crate) fn has_indicator(&self) -> bool {
        self.any_working
            || self.any_waiting_permission
            || self.any_waiting_question
            || self.any_unseen
    }
}
