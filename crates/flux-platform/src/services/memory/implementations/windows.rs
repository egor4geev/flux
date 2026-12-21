//! Windows: the private working set from `GetProcessMemoryInfo`, the committed memory split into
//! the process heaps (`HeapSummary`) and the rest of the private memory (a `VirtualQuery` walk),
//! the video memory from DXGI.

use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE};
use windows_sys::Win32::System::Memory::{
    GetProcessHeaps, HEAP_SUMMARY, HeapSummary, MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION,
    VirtualQuery,
};
use windows_sys::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::services::memory::{MemoryKind, ProcessMemory};

fn counters(process: HANDLE) -> Option<PROCESS_MEMORY_COUNTERS_EX2> {
    // SAFETY: the struct is plain data, its size set first as the call requires; the EX2 form is
    // asked for by that size.
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = zeroed();
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let read = GetProcessMemoryInfo(
            process,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        );
        (read != 0).then_some(counters)
    }
}

/// The committed bytes of the process heaps.
fn heaps() -> u64 {
    heap_summaries()
        .iter()
        .map(|summary| summary.cbCommitted as u64)
        .sum()
}

/// The bytes allocated from the process heaps and not freed (Rust's allocator and the C
/// runtime's both take from them).
pub fn heap_in_use() -> Option<u64> {
    let summaries = heap_summaries();
    (!summaries.is_empty()).then(|| {
        summaries
            .iter()
            .map(|summary| summary.cbAllocated as u64)
            .sum()
    })
}

/// The summary of each heap of the process.
fn heap_summaries() -> Vec<HEAP_SUMMARY> {
    // SAFETY: the first call asks for the count; the second fills at most the buffer. Each heap's
    // summary is a plain struct with its size set first.
    unsafe {
        let count = GetProcessHeaps(0, std::ptr::null_mut());
        let mut handles: Vec<HANDLE> = vec![std::ptr::null_mut(); count as usize + 8];
        let filled = GetProcessHeaps(handles.len() as u32, handles.as_mut_ptr());
        handles.truncate((filled as usize).min(handles.len()));
        handles
            .into_iter()
            .filter_map(|heap| {
                let mut summary: HEAP_SUMMARY = zeroed();
                summary.cb = size_of::<HEAP_SUMMARY>() as u32;
                (HeapSummary(heap, 0, &mut summary) != 0).then_some(summary)
            })
            .collect()
    }
}

/// The committed private memory of the process, by a walk over its address space.
fn private_committed() -> u64 {
    let mut total = 0u64;
    let mut address = 0usize;
    loop {
        // SAFETY: the struct is plain data the call fills; any address may be asked about.
        let (read, info) = unsafe {
            let mut info: MEMORY_BASIC_INFORMATION = zeroed();
            let read = VirtualQuery(
                address as *const _,
                &mut info,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            );
            (read, info)
        };
        if read == 0 || info.RegionSize == 0 {
            break;
        }
        if info.State == MEM_COMMIT && info.Type == MEM_PRIVATE {
            total += info.RegionSize as u64;
        }
        let Some(next) = (info.BaseAddress as usize).checked_add(info.RegionSize) else {
            break;
        };
        address = next;
    }
    total
}

/// The video memory the process uses: dedicated and shared, summed over the adapters.
fn video() -> Option<u64> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL,
        DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIFactory1,
    };
    use windows::core::Interface;
    // SAFETY: COM calls on interfaces the factory returned; the info structs are plain data the
    // calls fill.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut total = 0u64;
        let mut index = 0;
        while let Ok(adapter) = factory.EnumAdapters1(index) {
            index += 1;
            let Ok(adapter) = adapter.cast::<IDXGIAdapter3>() else {
                continue;
            };
            for group in [
                DXGI_MEMORY_SEGMENT_GROUP_LOCAL,
                DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL,
            ] {
                let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                if adapter.QueryVideoMemoryInfo(0, group, &mut info).is_ok() {
                    total += info.CurrentUsage;
                }
            }
        }
        Some(total)
    }
}

pub(super) fn this_process() -> Option<ProcessMemory> {
    // SAFETY: the pseudo handle of this process needs no closing.
    let counters = counters(unsafe { GetCurrentProcess() })?;
    let committed = counters.PrivateUsage as u64;
    let heap = heaps();
    let private = private_committed();
    Some(
        ProcessMemory {
            total: counters.PrivateWorkingSetSize as u64,
            peak: Some(counters.PeakWorkingSetSize as u64),
            parts_of: committed,
            committed: Some(committed),
            video: video(),
            ..ProcessMemory::default()
        }
        .with_parts([
            (MemoryKind::Heap, heap),
            (MemoryKind::Anonymous, private.saturating_sub(heap)),
        ]),
    )
}

pub(super) fn of_pid(pid: u32) -> Option<u64> {
    // SAFETY: the handle is checked before use and closed after.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        // An ended process still opens while any handle to it lives (its counters then read a few
        // kilobytes): only one without an exit code counts.
        let mut code = 0;
        let running = GetExitCodeProcess(process, &mut code) != 0 && code == STILL_ACTIVE as u32;
        let read = if running { counters(process) } else { None };
        CloseHandle(process);
        read.map(|counters| counters.PrivateWorkingSetSize as u64)
    }
}
