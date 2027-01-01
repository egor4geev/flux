use flux_dap::FrameId;

/// Where a debugging was when a call looked at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace::debug_tools) struct Standing {
    /// The debugging.
    pub(in crate::workspace::debug_tools) number: u64,
    /// The call the program stood at; none — it was going.
    pub(in crate::workspace::debug_tools) at: Option<FrameId>,
}
