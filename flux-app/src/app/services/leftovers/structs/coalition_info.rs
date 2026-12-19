#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Default)]
pub(in crate::app::services::leftovers) struct CoalitionInfo {
    /// `COALITION_TYPE_RESOURCE`, `COALITION_TYPE_JETSAM`.
    pub(in crate::app::services::leftovers) ids: [u64; 2],
    pub(in crate::app::services::leftovers) reserved: [u64; 3],
}
