use super::super::enums::stop_reason::StopReason;
use super::breakpoint_id::BreakpointId;

/// Why a thread stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub reason: StopReason,
    /// What the adapter adds: the exception's text.
    pub text: Option<String>,
    /// The breakpoints it stands at.
    pub breakpoints: Vec<BreakpointId>,
}
