/// A breakpoint, for as long as Flux runs: a saved one gets another when it is read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BreakpointId(pub u64);
