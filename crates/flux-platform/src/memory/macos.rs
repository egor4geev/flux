//! macOS: the footprint from `task_info(TASK_VM_INFO)`, the parts from a walk over the regions
//! (`mach_vm_region_recurse`) by their tags. The tags are `VM_MEMORY_*` of the SDK's
//! `mach/vm_statistics.h`.

use std::mem::{size_of, zeroed};

use mach2::dyld::{_dyld_get_image_header, _dyld_get_image_vmaddr_slide, _dyld_image_count};
use mach2::kern_return::KERN_SUCCESS;
use mach2::message::mach_msg_type_number_t;
use mach2::task::task_info;
use mach2::task_info::{TASK_VM_INFO, task_vm_info};
use mach2::traps::mach_task_self;
use mach2::vm::{mach_vm_purgable_control, mach_vm_region_recurse};
use mach2::vm_purgable::{
    VM_PURGABLE_EMPTY, VM_PURGABLE_GET_STATE, VM_PURGABLE_STATE_MASK, VM_PURGABLE_VOLATILE,
};
use mach2::vm_region::vm_region_submap_info_64;
use mach2::vm_types::{mach_vm_address_t, mach_vm_size_t, natural_t};

use super::{MemoryKind, ProcessMemory};

/// `share_mode` of a region with no memory object behind it yet (`SM_EMPTY`).
const SM_EMPTY: u8 = 3;
/// The GPU's buffers (`VM_MEMORY_IOACCELERATOR`): the graphics ledger counts them, mapped or not.
const IOACCELERATOR: u32 = 100;

/// Where the system's shared libraries are mapped (`mach/shared_region.h`): their data pages the
/// process changed are private copies in this range, outside the submap of the libraries' code.
#[cfg(target_arch = "aarch64")]
const SHARED_REGION: std::ops::Range<u64> = 0x1_8000_0000..0x1_8000_0000 + 0xE_4000_0000;
#[cfg(target_arch = "x86_64")]
const SHARED_REGION: std::ops::Range<u64> = 0x7FF8_0000_0000..0x7FF8_0000_0000 + 0x7_FE00_0000;

/// The memory kind of a region: by its tag; `external` — a file is behind it; `image` — it lies in
/// [`SHARED_REGION`] or in a loaded program's segments ([`image_ranges`]). Untagged pages there or
/// with a file are the libraries' and the program's data the process changed (`footprint`'s
/// `__DATA*`, `__AUTH`); the rest of the untagged memory is anonymous — WebAssembly's linear
/// memories among it, even where they are copy-on-write copies of a module's image.
fn kind_of(tag: u32, external: bool, image: bool) -> MemoryKind {
    match tag {
        // MALLOC, _SMALL, _LARGE, _HUGE, REALLOC, _TINY, _LARGE_REUSABLE, _LARGE_REUSED, _NANO,
        // _MEDIUM, _PROB_GUARD.
        1..=4 | 6..=9 | 11..=13 => MemoryKind::Heap,
        // IOKIT, COREGRAPHICS, LAYERKIT, CGIMAGE, COREGRAPHICS_DATA … _XALLOC, GLSL, COREIMAGE,
        // IMAGEIO, COREUI, COREUIFILE, IOSURFACE, IOACCELERATOR, COREUI_CACHED_IMAGE_DATA.
        21 | 42 | 51 | 52 | 54..=58 | 66 | 68 | 70 | 76 | 77 | 88 | 100 | 103 => {
            MemoryKind::Graphics
        }
        // STACK.
        30 => MemoryKind::Stacks,
        // DYLIB, UNSHARED_PMAP (the shared libraries' pages made private), DYLD, DYLD_MALLOC.
        33 | 35 | 60 | 61 => MemoryKind::Code,
        0 if external || image => MemoryKind::Code,
        0 => MemoryKind::Anonymous,
        _ => MemoryKind::Other,
    }
}

/// A region the system may take back (a volatile purgeable object — GPU buffers kept for reuse):
/// `footprint` shows its pages as reclaimable, outside the footprint.
fn reclaimable(address: mach_vm_address_t) -> bool {
    let mut state = 0;
    // SAFETY: `state` is a local that outlives the call; the address is a region's start.
    let result = unsafe {
        mach_vm_purgable_control(mach_task_self(), address, VM_PURGABLE_GET_STATE, &mut state)
    };
    result == KERN_SUCCESS
        && matches!(
            state & VM_PURGABLE_STATE_MASK,
            VM_PURGABLE_VOLATILE | VM_PURGABLE_EMPTY
        )
}

/// `mach-o/loader.h`: the 64-bit header (the load commands follow it).
#[repr(C)]
struct MachHeader64 {
    _magic: u32,
    _cputype: i32,
    _cpusubtype: i32,
    _filetype: u32,
    ncmds: u32,
    _sizeofcmds: u32,
    _flags: u32,
    _reserved: u32,
}

/// `mach-o/loader.h`: what every load command starts with.
#[repr(C)]
struct LoadCommand {
    cmd: u32,
    cmdsize: u32,
}

/// `mach-o/loader.h`: a 64-bit segment.
#[repr(C)]
struct SegmentCommand64 {
    _cmd: u32,
    _cmdsize: u32,
    _segname: [u8; 16],
    vmaddr: u64,
    vmsize: u64,
    _fileoff: u64,
    _filesize: u64,
    _maxprot: i32,
    initprot: i32,
    _nsects: u32,
    _flags: u32,
}

const LC_SEGMENT_64: u32 = 0x19;

/// The address ranges of the loaded programs and libraries outside the shared libraries' range:
/// Flux itself first. Their data pages the process changed are private copies with no file behind
/// them, as WebAssembly's memories are; only the ranges tell them apart.
fn image_ranges() -> Vec<std::ops::Range<u64>> {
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

/// What a region counts as: its kind, and whether the system may take its pages back.
fn class_of(
    address: mach_vm_address_t,
    info: &vm_region_submap_info_64,
    depth: u32,
    images: &[std::ops::Range<u64>],
) -> Class {
    let kind = match depth {
        0 => kind_of(
            info.user_tag,
            info.external_pager != 0,
            SHARED_REGION.contains(&address) || images.iter().any(|range| range.contains(&address)),
        ),
        _ => MemoryKind::Code,
    };
    let reclaimable = info.pages_dirtied > 0 && depth == 0 && reclaimable(address);
    Class { kind, reclaimable }
}

struct Class {
    kind: MemoryKind,
    reclaimable: bool,
}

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
    /// The regions lie in the shared libraries' range ([`SHARED_REGION`]) or in a loaded
    /// program's segments.
    pub shared_region: bool,
    /// The system may take the regions' pages back (volatile purgeable).
    pub reclaimable: bool,
    pub regions: u32,
    pub dirty: u64,
    /// Compressed or swapped out.
    pub swapped: u64,
}

/// Every region of the process, summed by tag, sharing, backing and place.
pub fn regions_by_tag() -> Vec<RegionTotal> {
    let page = page_size();
    let images = image_ranges();
    let mut totals: Vec<RegionTotal> = Vec::new();
    walk(|address, info, depth| {
        let key = RegionTotal {
            tag: info.user_tag,
            share_mode: info.share_mode,
            external: info.external_pager != 0,
            shared_cache: depth > 0,
            shared_region: SHARED_REGION.contains(&address)
                || images.iter().any(|range| range.contains(&address)),
            reclaimable: class_of(address, info, depth, &images).reclaimable,
            ..RegionTotal::default()
        };
        let same = |total: &RegionTotal| {
            RegionTotal {
                regions: 0,
                dirty: 0,
                swapped: 0,
                ..*total
            } == key
        };
        let index = match totals.iter().position(same) {
            Some(index) => index,
            None => {
                totals.push(key);
                totals.len() - 1
            }
        };
        let total = &mut totals[index];
        total.regions += 1;
        total.dirty += u64::from(info.pages_dirtied) * page;
        total.swapped += u64::from(info.pages_swapped_out) * page;
    });
    totals.sort_by_key(|total| {
        (
            total.tag,
            total.share_mode,
            total.external,
            total.shared_cache,
            total.shared_region,
            total.reclaimable,
        )
    });
    totals
}

/// Calls `each` with every region that isn't a submap: its start, its info, and how deep in
/// submaps it is (the code of the system's shared libraries is inside one).
fn walk(mut each: impl FnMut(mach_vm_address_t, &vm_region_submap_info_64, u32)) {
    let mut address: mach_vm_address_t = 0;
    let mut depth: natural_t = 0;
    loop {
        let mut size: mach_vm_size_t = 0;
        // SAFETY: zeroes are a valid value of the plain struct the call fills.
        let mut info: vm_region_submap_info_64 = unsafe { zeroed() };
        let mut count = vm_region_submap_info_64::count();
        // SAFETY: every pointer is to a local that outlives the call; `count` is `info`'s size in
        // words, as the call takes it.
        let result = unsafe {
            mach_vm_region_recurse(
                mach_task_self(),
                &mut address,
                &mut size,
                &mut depth,
                (&mut info as *mut vm_region_submap_info_64).cast(),
                &mut count,
            )
        };
        if result != KERN_SUCCESS {
            break;
        }
        if info.is_submap != 0 {
            depth += 1;
            continue;
        }
        each(address, &info, depth);
        let Some(next) = address.checked_add(size) else {
            break;
        };
        address = next;
    }
}

/// The bytes allocated from malloc and not freed, in all of its zones (Rust's allocator and the
/// C libraries' alike).
pub fn heap_in_use() -> Option<u64> {
    // SAFETY: a plain struct the call fills; a null zone asks for the sum over all zones.
    let mut stats: libc::malloc_statistics_t = unsafe { zeroed() };
    unsafe { libc::malloc_zone_statistics(std::ptr::null_mut(), &mut stats) };
    Some(stats.size_in_use as u64)
}

fn page_size() -> u64 {
    // SAFETY: no pointers.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    u64::try_from(page).unwrap_or(16384)
}

fn vm_info() -> Option<task_vm_info> {
    // SAFETY: zeroes are a valid value of the plain struct the call fills; `count` is its size in
    // words (the kernel fills what its version has and says how much).
    unsafe {
        let mut info: task_vm_info = zeroed();
        let mut count =
            (size_of::<task_vm_info>() / size_of::<natural_t>()) as mach_msg_type_number_t;
        let result = task_info(
            mach_task_self(),
            TASK_VM_INFO,
            (&mut info as *mut task_vm_info).cast(),
            &mut count,
        );
        (result == KERN_SUCCESS).then_some(info)
    }
}

pub(super) fn this_process() -> Option<ProcessMemory> {
    let page = page_size();
    let mut parts: Vec<(MemoryKind, u64)> = Vec::new();
    let images = image_ranges();
    // The GPU's buffers the process owns and has mapped: the ledger counts them too.
    let mut owned_mapped = 0;
    walk(|address, info, depth| {
        if info.share_mode == SM_EMPTY {
            return;
        }
        let class = class_of(address, info, depth, &images);
        // Volatile pages are outside the footprint (and the ledger's footprint part).
        if class.reclaimable {
            return;
        }
        let bytes = (u64::from(info.pages_dirtied) + u64::from(info.pages_swapped_out)) * page;
        if info.user_tag == IOACCELERATOR {
            owned_mapped += bytes;
        }
        match parts.iter_mut().find(|(part, _)| *part == class.kind) {
            Some((_, sum)) => *sum += bytes,
            None => parts.push((class.kind, bytes)),
        }
    });
    let info = vm_info()?;
    let total = info.phys_footprint;
    // The GPU's memory the process owns: what it hasn't mapped is in no region, only here.
    let owned = info.ledger_tag_graphics_footprint + info.ledger_tag_graphics_footprint_compressed;
    let unmapped = u64::try_from(owned)
        .unwrap_or(0)
        .saturating_sub(owned_mapped);
    // Other tags are left to `Other`, with what the walk can't see (page tables, owned memory that
    // isn't graphics).
    parts.retain(|(kind, _)| *kind != MemoryKind::Other);
    parts.push((MemoryKind::GraphicsUnmapped, unmapped));
    let peak = u64::try_from(info.ledger_phys_footprint_peak).ok();
    Some(
        ProcessMemory {
            total,
            peak,
            parts_of: total,
            ..ProcessMemory::default()
        }
        .with_parts(parts),
    )
}

pub(super) fn of_pid(pid: u32) -> Option<u64> {
    let pid = libc::c_int::try_from(pid).ok()?;
    // SAFETY: zeroes are a valid value of the plain struct the call fills; the flavor says which
    // struct the buffer is.
    unsafe {
        let mut usage: libc::rusage_info_v4 = zeroed();
        let read = libc::proc_pid_rusage(
            pid,
            libc::RUSAGE_INFO_V4,
            (&mut usage as *mut libc::rusage_info_v4).cast(),
        );
        (read == 0).then_some(usage.ri_phys_footprint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_name_their_kinds() {
        assert_eq!(kind_of(2, false, false), MemoryKind::Heap);
        assert_eq!(kind_of(11, false, false), MemoryKind::Heap);
        assert_eq!(kind_of(88, false, false), MemoryKind::Graphics);
        assert_eq!(kind_of(100, false, false), MemoryKind::Graphics);
        assert_eq!(kind_of(30, false, false), MemoryKind::Stacks);
        assert_eq!(kind_of(0, false, false), MemoryKind::Anonymous);
        assert_eq!(kind_of(0, false, true), MemoryKind::Code);
        assert_eq!(kind_of(0, true, false), MemoryKind::Code);
        assert_eq!(kind_of(73, false, false), MemoryKind::Other);
    }

    /// Untagged private memory, as WebAssembly's linear memories are, counts as anonymous.
    #[test]
    fn anonymous_memory_is_anonymous() {
        const SIZE: usize = 16 << 20;
        let _turn = crate::memory::MEASURING
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // SAFETY: a fresh private mapping, written within its size, unmapped at the end.
        unsafe {
            let map = libc::mmap(
                std::ptr::null_mut(),
                SIZE,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            );
            assert_ne!(map, libc::MAP_FAILED);
            std::ptr::write_bytes(map.cast::<u8>(), 1, SIZE);
            let memory = this_process().expect("this process's memory");
            libc::munmap(map, SIZE);
            assert!(
                memory.part(MemoryKind::Anonymous) >= SIZE as u64,
                "{memory:?}"
            );
        }
    }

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

    #[test]
    fn the_walk_sees_the_heap() {
        let _turn = crate::memory::MEASURING
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let ballast = vec![1u8; 16 << 20];
        let heap: u64 = regions_by_tag()
            .iter()
            .filter(|total| {
                kind_of(total.tag, total.external, total.shared_region) == MemoryKind::Heap
            })
            .map(|total| total.dirty + total.swapped)
            .sum();
        assert!(heap >= 16 << 20, "{heap}");
        assert_eq!(ballast[ballast.len() - 1], 1);
    }
}
