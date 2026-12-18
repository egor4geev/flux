use crate::agents::model::status::{Glance, GlanceState};

impl Glance {
    /// The session works: the clocks of its badge and tooltip tick (background tasks alone show a
    /// count, not a clock — a dev server may run for hours).
    pub fn is_live(&self) -> bool {
        matches!(self.state, GlanceState::Working | GlanceState::Starting)
    }
}
