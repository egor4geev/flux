//! The saved choice of tool on the right.

/// The tool window of the island on the right (plugins' windows aren't remembered). Claude's
/// window was here until the console took the left island: an old `"claude"` loads as none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightIsland {
    Notifications,
}
