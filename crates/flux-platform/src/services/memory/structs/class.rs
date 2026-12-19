use crate::services::memory::MemoryKind;

pub(in crate::services::memory) struct Class {
    pub(in crate::services::memory) kind: MemoryKind,
    pub(in crate::services::memory) reclaimable: bool,
}
