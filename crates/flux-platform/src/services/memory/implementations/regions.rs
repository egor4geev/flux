use std::mem::zeroed;

use mach2::kern_return::KERN_SUCCESS;
use mach2::traps::mach_task_self;
use mach2::vm::{mach_vm_purgable_control, mach_vm_region_recurse};
use mach2::vm_purgable::{
    VM_PURGABLE_EMPTY, VM_PURGABLE_GET_STATE, VM_PURGABLE_STATE_MASK, VM_PURGABLE_VOLATILE,
};
use mach2::vm_region::vm_region_submap_info_64;
use mach2::vm_types::{mach_vm_address_t, mach_vm_size_t, natural_t};

use crate::services::memory::{Class, MemoryKind, RegionTotal, SHARED_REGION, image_ranges};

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

/// What a region counts as: its kind, and whether the system may take its pages back.
pub(in crate::services::memory) fn class_of(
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
pub(in crate::services::memory) fn walk(
    mut each: impl FnMut(mach_vm_address_t, &vm_region_submap_info_64, u32),
) {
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

pub(in crate::services::memory) fn page_size() -> u64 {
    // SAFETY: no pointers.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    u64::try_from(page).unwrap_or(16384)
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
