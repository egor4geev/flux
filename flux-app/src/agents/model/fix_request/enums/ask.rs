//! The ready requests of the menus.

/// The ready requests of the menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Explain,
    Fix,
    FindProblems,
    WriteTests,
    Document,
}
