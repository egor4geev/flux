//! A row in the system process list.

/// A process in the system's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    /// The process that started it. Windows reuses ids: once the parent has ended, its id may
    /// belong to a newer process ([`descendants`](crate::process::descendants) checks the start times).
    pub parent: u32,
    /// The executable's file name: `cargo.exe`.
    pub name: String,
}
