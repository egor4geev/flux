use std::path::PathBuf;

use super::breakpoint_details::BreakpointDetails;
use super::breakpoint_id::BreakpointId;

/// Where the program stops, or what it says there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breakpoint {
    pub id: BreakpointId,
    /// The file, absolute.
    pub path: PathBuf,
    /// Its line, from 0.
    pub line: usize,
    /// Off, it stays where it is and does nothing.
    pub enabled: bool,
    pub details: BreakpointDetails,
}
