use std::path::PathBuf;

use flux_dap::BreakpointId;
use gpui::SharedString;

use crate::editor::api::BreakpointSign;

/// A breakpoint in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::debug) struct BreakpointRow {
    pub(in crate::debug) id: BreakpointId,
    pub(in crate::debug) path: PathBuf,
    /// From 0.
    pub(in crate::debug) line: usize,
    pub(in crate::debug) enabled: bool,
    pub(in crate::debug) sign: BreakpointSign,
    /// "orders.py:12".
    pub(in crate::debug) place: SharedString,
    /// As much of its folder as tells it from another file of this name; nothing — there is none.
    pub(in crate::debug) folder: SharedString,
    /// What is written in it.
    pub(in crate::debug) text: SharedString,
}
