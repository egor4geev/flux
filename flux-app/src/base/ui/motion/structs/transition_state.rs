use std::time::Instant;

pub(in crate::base::ui::motion) struct TransitionState<T> {
    pub(in crate::base::ui::motion) from: T,
    pub(in crate::base::ui::motion) to: T,
    pub(in crate::base::ui::motion) since: Instant,
}
