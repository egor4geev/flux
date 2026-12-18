use std::time::Instant;

/// Something that has left — a closed popover, a dismissed card — kept for its exit: drawn, fading
/// out, taking no input ([`inert`](crate::base::ui::motion::implementations::inert::inert)), until [`Leaving::done`].
pub struct Leaving<T> {
    pub value: T,
    pub since: Instant,
}
