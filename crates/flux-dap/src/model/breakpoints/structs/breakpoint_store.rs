use crate::api::Breakpoint;

/// The breakpoints of a project, one on a line at most.
#[derive(Clone, Debug, Default)]
pub struct BreakpointStore {
    /// By file, then by line.
    pub(in crate::model::breakpoints) items: Vec<Breakpoint>,
    /// None of them counts, whatever each says of itself.
    pub(in crate::model::breakpoints) muted: bool,
    /// The id given last.
    pub(in crate::model::breakpoints) last_id: u64,
}
