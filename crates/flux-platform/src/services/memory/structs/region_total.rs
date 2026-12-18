/// The regions of one tag, kind of sharing and backing, summed: what the report's parts are made
/// of (and how they were checked against `vmmap`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegionTotal {
    pub tag: u32,
    /// `SM_*` of `mach/vm_region.h`.
    pub share_mode: u8,
    /// A file is behind the regions.
    pub external: bool,
    /// The regions are in the system's shared libraries (inside a submap).
    pub shared_cache: bool,
    /// The regions lie in the shared libraries' range (`SHARED_REGION`) or in a loaded
    /// program's segments.
    pub shared_region: bool,
    /// The system may take the regions' pages back (volatile purgeable).
    pub reclaimable: bool,
    pub regions: u32,
    pub dirty: u64,
    /// Compressed or swapped out.
    pub swapped: u64,
}
