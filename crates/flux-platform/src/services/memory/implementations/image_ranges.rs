use mach2::dyld::{_dyld_get_image_header, _dyld_get_image_vmaddr_slide, _dyld_image_count};

use crate::services::memory::{LoadCommand, MachHeader64, SegmentCommand64};

/// Where the system's shared libraries are mapped (`mach/shared_region.h`): their data pages the
/// process changed are private copies in this range, outside the submap of the libraries' code.
#[cfg(target_arch = "aarch64")]
pub(in crate::services::memory) const SHARED_REGION: std::ops::Range<u64> =
    0x1_8000_0000..0x1_8000_0000 + 0xE_4000_0000;

#[cfg(target_arch = "x86_64")]
pub(in crate::services::memory) const SHARED_REGION: std::ops::Range<u64> =
    0x7FF8_0000_0000..0x7FF8_0000_0000 + 0x7_FE00_0000;

const LC_SEGMENT_64: u32 = 0x19;

/// The address ranges of the loaded programs and libraries outside the shared libraries' range:
/// Flux itself first. Their data pages the process changed are private copies with no file behind
/// them, as WebAssembly's memories are; only the ranges tell them apart.
pub(in crate::services::memory) fn image_ranges() -> Vec<std::ops::Range<u64>> {
    let mut ranges = Vec::new();
    // SAFETY: dyld's list is read by index (a header of an index past its end is null); a header
    // and its load commands stay mapped while the image is loaded, and Flux unloads none.
    unsafe {
        for index in 0.._dyld_image_count() {
            let header = _dyld_get_image_header(index).cast::<MachHeader64>();
            if header.is_null() || SHARED_REGION.contains(&(header as u64)) {
                continue;
            }
            let slide = _dyld_get_image_vmaddr_slide(index) as u64;
            let mut command = header.add(1).cast::<u8>();
            for _ in 0..(*header).ncmds {
                let load = command.cast::<LoadCommand>().read_unaligned();
                if load.cmd == LC_SEGMENT_64 {
                    let segment = command.cast::<SegmentCommand64>().read_unaligned();
                    // `__PAGEZERO` (no access) covers the low 4 GB: not the image's.
                    if segment.initprot != 0 && segment.vmsize > 0 {
                        let start = segment.vmaddr.wrapping_add(slide);
                        ranges.push(start..start + segment.vmsize);
                    }
                }
                command = command.add(load.cmdsize as usize);
            }
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flux's own data is among the images' ranges; a heap allocation isn't.
    #[test]
    fn images_hold_the_programs_data() {
        static DATA: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let images = image_ranges();
        let data = &DATA as *const _ as u64;
        assert!(images.iter().any(|range| range.contains(&data)));
        let heap = Box::new(1u64);
        let heap = &*heap as *const u64 as u64;
        assert!(!images.iter().any(|range| range.contains(&heap)));
    }
}
