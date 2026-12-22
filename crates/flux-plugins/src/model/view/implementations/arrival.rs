use crate::base::motion;
use crate::model::view::Arrival;

impl Arrival {
    pub(crate) fn curve(&self) -> motion::Curve {
        if self.side == 0. {
            motion::SMOOTH
        } else {
            motion::BOUNCE
        }
    }

    pub(in crate::model::view) fn running(&self) -> bool {
        motion::running(self.since, self.curve())
    }
}
