use flux_dap::Breakpoint;

/// What a project keeps about its debugging between the launches of Flux.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SavedDebug {
    /// Their ids are of this launch only.
    pub(crate) breakpoints: Vec<Breakpoint>,
    /// None of them counts for now.
    pub(crate) muted: bool,
}
