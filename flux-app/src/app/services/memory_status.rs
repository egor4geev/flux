//! Flux's memory in the status bar (release 0.9.0): off by default, turned on in Settings →
//! Memory. One value for the whole app, read every [`TICK`] by one timer (not one per window) with
//! a single cheap call ([`flux_platform::memory::of_pid`]); every window's status bar shows it, and
//! a click opens the memory report in that window. Turned off, the timer stops and the item goes
//! at once.

/// The structs, one per file.
mod structs {
    pub(super) mod global_memory_status;
    pub(super) mod memory_readout;
}
/// The code: the global, the value's timer, the status bar's item.
mod implementations {
    mod global_memory_status;
    pub(super) mod memory_readout;
    pub(super) mod status_item;
}

#[cfg(doc)]
use implementations::memory_readout::TICK;
pub use implementations::status_item::init;
pub use implementations::status_item::status_item;
use structs::global_memory_status::GlobalMemoryStatus;
pub use structs::memory_readout::MemoryStatus;
