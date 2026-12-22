use gpui::Entity;

use crate::app::services::memory_status::MemoryStatus;

pub(in crate::app::services::memory_status) struct GlobalMemoryStatus(
    pub(in crate::app::services::memory_status) Entity<MemoryStatus>,
);
