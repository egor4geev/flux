use crate::base::motion;
use crate::plugins::ui::view::Arrival;

impl Arrival {
    pub(in crate::plugins::ui::view) fn curve(&self) -> motion::Curve {
        if self.side == 0. {
            motion::SMOOTH
        } else {
            motion::BOUNCE
        }
    }

    pub(in crate::plugins::ui::view) fn running(&self) -> bool {
        motion::running(self.since, self.curve())
    }
}
