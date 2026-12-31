use std::collections::BTreeMap;

use flux_dap::Breakpoint;

/// What a project keeps about its debugging between the launches of Flux.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SavedDebug {
    /// Their ids are of this launch only.
    pub(crate) breakpoints: Vec<Breakpoint>,
    /// None of them counts for now.
    pub(crate) muted: bool,
    /// The expressions watched at every stop, in their order.
    pub(crate) watches: Vec<String>,
    /// The exceptions to stop at, by the adapters' ids: the ids of their filters. An adapter that
    /// isn't here is asked for what it advises.
    pub(crate) exceptions: BTreeMap<String, Vec<String>>,
}
