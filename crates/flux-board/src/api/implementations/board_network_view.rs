use crate::api::BoardNetworkView;

impl BoardNetworkView {
    /// True when this view belongs to `board_id` (or is a standalone board without a deck ID).
    pub fn applies_to(&self, board_id: Option<&str>) -> bool {
        match (self.board_id.as_deref(), board_id) {
            (Some(owner), Some(target)) => owner == target,
            (None, None) => true,
            _ => false,
        }
    }

    pub fn has_pending_for(&self, board_id: &str) -> bool {
        self.board_id.as_deref() == Some(board_id) && self.pending.is_some()
    }

    pub fn shows_bar(&self, board_id: Option<&str>) -> bool {
        self.applies_to(board_id) && (self.pending.is_some() || self.panel_open)
    }
}
