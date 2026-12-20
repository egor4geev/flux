use crate::base::model::motion::{Animatable, Curve, TransitionState};

impl<T: Animatable> TransitionState<T> {
    pub(in crate::base) fn value(&self, curve: Curve) -> (T, bool) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_endpoints_are_already_done() {
        let state = TransitionState {
            from: 3.,
            to: 3.,
            since: std::time::Instant::now(),
        };
        assert_eq!(state.value(crate::base::model::motion::SMOOTH), (3., true));
    }
}
