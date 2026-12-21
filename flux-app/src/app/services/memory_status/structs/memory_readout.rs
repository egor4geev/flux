use gpui::Task;

/// The value every status bar shows, and the timer that reads it while the setting is on.
pub struct MemoryStatus {
    /// Flux's memory, as the system's monitor shows it; `None` while off, or where the system
    /// won't tell.
    pub(in crate::app::services::memory_status) bytes: Option<u64>,
    pub(in crate::app::services::memory_status) timer: Option<Task<()>>,
}
