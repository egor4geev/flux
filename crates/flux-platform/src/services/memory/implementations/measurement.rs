use crate::services::memory::ProcessMemory;
#[cfg(target_os = "macos")]
use crate::services::memory::macos;
#[cfg(windows)]
use crate::services::memory::windows;

/// Tests that measure this process take turns: another test's allocation between a walk and the
/// total would show as an excess.
#[cfg(test)]
pub(in crate::services::memory) static MEASURING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The memory of this process. `None` when the system won't tell (or on a system Flux doesn't
/// count memory on yet).
pub fn this_process() -> Option<ProcessMemory> {
    #[cfg(target_os = "macos")]
    return macos::this_process();
    #[cfg(windows)]
    return windows::this_process();
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

/// The bytes the process has allocated from its heap and not freed — what its data takes, without
/// the heap's free room and its own bookkeeping (the memory report's «Heap» card). `None` on a
/// system Flux doesn't count memory on.
pub fn heap_in_use() -> Option<u64> {
    #[cfg(target_os = "macos")]
    return macos::heap_in_use();
    #[cfg(windows)]
    return windows::heap_in_use();
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

/// The memory of another process, as the system's monitor shows it (macOS: the physical
/// footprint; Windows: the private working set). `None` for a process that has ended or that this
/// one may not read.
pub fn of_pid(pid: u32) -> Option<u64> {
    #[cfg(target_os = "macos")]
    return macos::of_pid(pid);
    #[cfg(windows)]
    return windows::of_pid(pid);
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = pid;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use crate::services::memory::MemoryKind;

    /// The process has memory, its parts add up to no more than the total (the walk and the
    /// total are a moment apart: a little slack), and another process's count of it is about the
    /// same.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn this_process_adds_up() {
        let _turn = MEASURING.lock().unwrap_or_else(|e| e.into_inner());
        let ballast = vec![1u8; 32 << 20];
        let memory = this_process().expect("this process's memory");
        assert!(memory.total > 32 << 20, "{memory:?}");
        assert!(memory.excess < 8 << 20, "{memory:?}");
        let sum: u64 = memory.parts.iter().map(|(_, bytes)| bytes).sum();
        assert!(sum <= memory.parts_of + (8 << 20), "{memory:?}");
        #[cfg(target_os = "macos")]
        assert!(memory.part(MemoryKind::Heap) >= 32 << 20, "{memory:?}");
        let other = of_pid(std::process::id()).expect("by pid");
        let difference = other.abs_diff(memory.total);
        assert!(difference < memory.total / 10, "{other} vs {memory:?}");
        assert_eq!(ballast.iter().map(|&b| b as usize).sum::<usize>(), 32 << 20);
    }

    #[test]
    fn an_ended_process_has_no_memory() {
        let mut child = std::process::Command::new(if cfg!(windows) { "cmd" } else { "true" })
            .args(if cfg!(windows) {
                &["/c", "exit"][..]
            } else {
                &[][..]
            })
            .spawn()
            .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        drop(child);
        assert_eq!(of_pid(pid), None);
    }
}
