//! The rows of the list of breakpoints.

mod structs {
    pub(super) mod breakpoint_row;
}

mod implementations {
    pub(super) mod rows;
}

pub(in crate::debug) use implementations::rows::{name, rows};
pub(in crate::debug) use structs::breakpoint_row::BreakpointRow;
