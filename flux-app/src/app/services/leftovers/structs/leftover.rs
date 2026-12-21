/// A process of Flux's coalition running on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Leftover {
    pub pid: i32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: String,
    /// When it started (seconds, microseconds): the pid is checked again before a signal, it may have
    /// been reused.
    pub(in crate::app::services::leftovers) started: (u64, u64),
}
