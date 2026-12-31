//! The breakpoints in the gutters of the window's documents: shown as the debugger has them, set and
//! taken away by a click, moved with the code by the edits.

mod structs {
    pub(super) mod breakpoint_marks;
    pub(super) mod marked_file;
}

mod implementations {
    mod breakpoint_marks;
}

pub(crate) use structs::breakpoint_marks::BreakpointMarks;
use structs::marked_file::MarkedFile;
