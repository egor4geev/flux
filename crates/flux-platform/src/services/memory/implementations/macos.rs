//! macOS: the footprint from `task_info(TASK_VM_INFO)`, the parts from a walk over the regions
//! (`mach_vm_region_recurse`) by their tags. The tags are `VM_MEMORY_*` of the SDK's
//! `mach/vm_statistics.h`.

use std::mem::{size_of, zeroed};

use mach2::kern_return::KERN_SUCCESS;
use mach2::message::mach_msg_type_number_t;
use mach2::task::task_info;
use mach2::task_info::{TASK_VM_INFO, task_vm_info};
use mach2::traps::mach_task_self;
use mach2::vm_types::natural_t;

use crate::services::memory::{MemoryKind, ProcessMemory, class_of, image_ranges, page_size, walk};

/// `share_mode` of a region with no memory object behind it yet (`SM_EMPTY`).
const SM_EMPTY: u8 = 3;

/// The GPU's buffers (`VM_MEMORY_IOACCELERATOR`): the graphics ledger counts them, mapped or not.
const IOACCELERATOR: u32 = 100;

/// The bytes allocated from malloc and not freed, in all of its zones (Rust's allocator and the
/// C libraries' alike).
pub fn heap_in_use() -> Option<u64> {
    // SAFETY: a plain struct the call fills; a null zone asks for the sum over all zones.
    let mut stats: libc::malloc_statistics_t = unsafe { zeroed() };
    unsafe { libc::malloc_zone_statistics(std::ptr::null_mut(), &mut stats) };
    Some(stats.size_in_use as u64)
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
}
