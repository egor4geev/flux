use std::time::Instant;

pub(in crate::base) struct TransitionState<T> {
    pub(in crate::base) from: T,
    pub(in crate::base) to: T,
    pub(in crate::base) since: Instant,
}
