//! What memory reports and process lists contain and how to start a program out of sight.

/// The kinds of memory a process uses.
mod enums {
    pub(super) mod memory_kind;
}
/// The record for a running process and what a program has printed.
mod structs {
    pub(super) mod printed;
    pub(super) mod process_entry;
}
/// Extensions to the standard library.
mod traits {
    pub(super) mod background;
}

pub use enums::memory_kind::MemoryKind;
pub use structs::printed::Printed;
pub use structs::process_entry::ProcessEntry;
pub use traits::background::Background;
