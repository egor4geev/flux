//! How much memory a process takes, as the system's monitor counts it, and what it is made of
//! (the memory report, release 0.9.0).
//!
//! - macOS: the total is the physical footprint (`phys_footprint`, Activity Monitor's «Memory»).
//!   The parts come from a walk over the process's memory regions, summed by the tag each region
//!   carries (dirty and compressed pages, as `footprint` counts them), and from the graphics
//!   ledger: textures the GPU keeps for the process are in no region.
//! - Windows: the total is the private working set (Task Manager's «Memory»). The parts are of the
//!   committed memory (`PrivateUsage`): the process heaps and the rest of the private memory. The
//!   process's video memory (DXGI) is beside the total, not in it.
//!
//! What the parts don't explain is shown as [`MemoryKind::Other`], never dropped. A walk takes a few
//! milliseconds: not for the UI thread.

/// Memory reports and Mach-O records, one struct per file.
mod structs {
    #[cfg(target_os = "macos")]
    pub(super) mod class;
    #[cfg(target_os = "macos")]
    pub(super) mod load_command;
    #[cfg(target_os = "macos")]
    pub(super) mod mach_header64;
    pub(super) mod process_memory;
    #[cfg(target_os = "macos")]
    pub(super) mod region_total;
    #[cfg(target_os = "macos")]
    pub(super) mod segment_command64;
}
/// Report calculations and platform measurements.
mod implementations {
    #[cfg(target_os = "macos")]
    pub(super) mod image_ranges;
    #[cfg(target_os = "macos")]
    pub(super) mod macos;
    pub(super) mod measurement;
    mod process_memory;
    #[cfg(target_os = "macos")]
    pub(super) mod regions;
    #[cfg(windows)]
    pub(super) mod windows;
}

pub use crate::api::MemoryKind;
#[cfg(target_os = "macos")]
use implementations::image_ranges::{SHARED_REGION, image_ranges};
#[cfg(target_os = "macos")]
use implementations::macos;
#[cfg(all(test, target_os = "macos"))]
use implementations::measurement::MEASURING;
pub use implementations::measurement::{heap_in_use, of_pid, this_process};
#[cfg(target_os = "macos")]
pub use implementations::regions::regions_by_tag;
#[cfg(target_os = "macos")]
use implementations::regions::{class_of, page_size, walk};
#[cfg(windows)]
use implementations::windows;
#[cfg(target_os = "macos")]
use structs::class::Class;
#[cfg(target_os = "macos")]
use structs::load_command::LoadCommand;
#[cfg(target_os = "macos")]
use structs::mach_header64::MachHeader64;
pub use structs::process_memory::ProcessMemory;
#[cfg(target_os = "macos")]
pub use structs::region_total::RegionTotal;
#[cfg(target_os = "macos")]
use structs::segment_command64::SegmentCommand64;
