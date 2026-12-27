/// Bound to the mounted document. Dropping the native page discards all grants and requests.
#[derive(Default)]
pub(in crate::workspace) struct PageAccess {
    pub(in crate::workspace::library) gate: flux_board::BoardAccess,
    pub(in crate::workspace::library) request: Option<(u64, u32)>,
    pub(in crate::workspace::library) expanded: bool,
    pub(in crate::workspace::library) shown: Option<std::time::Instant>,
}
