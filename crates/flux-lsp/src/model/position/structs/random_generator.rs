/// A tiny deterministic generator: tests don't need a `rand` dependency.
pub(crate) struct Rng(pub(in crate::model::position) u64);
