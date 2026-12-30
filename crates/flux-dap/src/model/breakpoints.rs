//! The breakpoints of a project. They live here whether a session goes on or not: the gutter, the
//! panel and the session show and get these.

mod structs {
    pub(super) mod breakpoint_store;
}

mod implementations {
    mod breakpoint_store;
}

pub use structs::breakpoint_store::BreakpointStore;
