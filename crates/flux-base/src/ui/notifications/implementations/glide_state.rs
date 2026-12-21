use crate::motion;
use crate::ui::notifications::GlideState;

impl GlideState {
    /// The shift now, and whether the glide is over.
    pub(in crate::ui::notifications) fn shift(&self) -> (f32, bool) {
        if self.from == 0. {
            return (0., true);
        }
        let (t, done) = motion::SMOOTH.at(self.since.elapsed());
        (self.from * (1. - t), done)
    }
}
