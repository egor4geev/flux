use crate::base::model::region_guard::{RouteOutcome, RouteState};

impl Default for RouteState {
    fn default() -> Self {
        Self {
            outcome: RouteOutcome::Checking,
            check: None,
            generation: 0,
            timer: None,
        }
    }
}
