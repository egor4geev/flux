use crate::services::memory::MemoryKind;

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
