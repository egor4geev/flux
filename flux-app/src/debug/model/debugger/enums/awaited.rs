use flux_dap::{FrameId, VariablesRef};

/// Something asked about the place where the program stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::debug::model::debugger) enum Awaited {
    Scopes(FrameId),
    Variables(VariablesRef),
    /// A watch, by its request.
    Watch(u64),
}
