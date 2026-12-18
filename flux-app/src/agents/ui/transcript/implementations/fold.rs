use crate::agents::ui::transcript::Fold;
use crate::base::motion;

impl Fold {
    /// The share of the body shown now, 0 → 1.
    pub(in crate::agents::ui::transcript) fn shown(&self) -> f32 {
        let target = if self.open { 1. } else { 0. };
        motion::lerp(
            self.from,
            target,
            motion::progress(self.since, motion::SMOOTH),
        )
    }

    pub(in crate::agents::ui::transcript) fn running(&self) -> bool {
        motion::running(self.since, motion::SMOOTH)
    }
}
