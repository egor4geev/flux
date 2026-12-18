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

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::{RegionTotal, regions_by_tag};

/// Tests that measure this process take turns: another test's allocation between a walk and the
/// total would show as an excess.
#[cfg(test)]
static MEASURING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What a part of a process's memory is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryKind {
    /// What the program allocated: `malloc`'s zones (macOS), the process heaps (Windows).
    Heap,
    /// Graphics buffers mapped into the process: the windows' surfaces, the GPU's buffers, images.
    Graphics,
    /// Graphics the process owns but hasn't mapped: textures in the GPU's own memory (macOS).
    GraphicsUnmapped,
    /// Memory with no tag and no file behind it: WebAssembly's linear memories, compiled code,
    /// other mappings (macOS); the private memory outside the heaps (Windows).
    Anonymous,
    /// The threads' stacks.
    Stacks,
    /// Pages of the program and its libraries changed in memory (macOS).
    Code,
    /// The rest: what the other parts don't explain.
    Other,
}

/// The memory of this process: the total and its parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessMemory {
    /// What the system's monitor shows for the process.
    pub total: u64,
    /// The most it has been since it started, when the system tells.
    pub peak: Option<u64>,
    /// What [`Self::parts`] add up to: [`Self::total`] on macOS, the committed memory on Windows.
    pub parts_of: u64,
    /// The parts, the largest first, then [`MemoryKind::Other`]: what is left of `parts_of`.
    pub parts: Vec<(MemoryKind, u64)>,
    /// How much the parts exceed `parts_of` by, when they do (then `Other` is zero): the walk and
    /// the total are read a moment apart.
    pub excess: u64,
    /// Windows: the committed private memory (`PrivateUsage`).
    pub committed: Option<u64>,
    /// Windows: the video memory the process uses on all adapters (dedicated and shared), outside
    /// [`Self::total`].
    pub video: Option<u64>,
}

impl ProcessMemory {
    /// Sorts `parts` (zeros dropped) and adds what is left of `parts_of` as `Other`.
    fn with_parts(mut self, parts: impl IntoIterator<Item = (MemoryKind, u64)>) -> Self {
        let mut parts: Vec<(MemoryKind, u64)> =
            parts.into_iter().filter(|(_, bytes)| *bytes > 0).collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.1));
        let sum: u64 = parts.iter().map(|(_, bytes)| bytes).sum();
        self.excess = sum.saturating_sub(self.parts_of);
        parts.push((MemoryKind::Other, self.parts_of.saturating_sub(sum)));
        self.parts = parts;
        self
    }

    /// The bytes of a part, zero when there's none.
    pub fn part(&self, kind: MemoryKind) -> u64 {
        self.parts
            .iter()
            .filter(|(part, _)| *part == kind)
            .map(|(_, bytes)| bytes)
            .sum()
    }
}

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

    #[test]
    fn the_rest_is_other_and_an_excess_is_kept() {
        let memory = ProcessMemory {
            total: 100,
            parts_of: 100,
            ..ProcessMemory::default()
        }
        .with_parts([
            (MemoryKind::Heap, 30),
            (MemoryKind::Graphics, 50),
            (MemoryKind::Stacks, 0),
        ]);
        assert_eq!(
            memory.parts,
            [
                (MemoryKind::Graphics, 50),
                (MemoryKind::Heap, 30),
                (MemoryKind::Other, 20)
            ]
        );
        assert_eq!(memory.excess, 0);
        let over = ProcessMemory {
            parts_of: 10,
            ..ProcessMemory::default()
        }
        .with_parts([(MemoryKind::Heap, 12)]);
        assert_eq!(over.part(MemoryKind::Other), 0);
        assert_eq!(over.excess, 2);
    }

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
