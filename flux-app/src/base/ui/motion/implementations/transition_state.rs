use crate::base::ui::motion::{Animatable, Curve, TransitionState};

impl<T: Animatable> TransitionState<T> {
    pub(in crate::base::ui::motion) fn value(&self, curve: Curve) -> (T, bool) {
        if self.from == self.to {
            return (self.to, true);
        }
        let (t, done) = curve.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (T::lerp(self.from, self.to, t), false)
        }
    }
}
