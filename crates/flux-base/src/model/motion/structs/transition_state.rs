use std::time::Instant;

pub struct TransitionState<T> {
    pub(crate) from: T,
    pub(crate) to: T,
    pub(crate) since: Instant,
}
