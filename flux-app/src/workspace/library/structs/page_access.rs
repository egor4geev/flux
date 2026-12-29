use std::time::Instant;

/// Bound to one mounted document. Session requests live only in memory; `Allow always` grants
/// persist as salted SHA-256 fingerprints scoped to `(board scope, HTML content hash, exact URL)`.
#[derive(Default)]
pub(in crate::workspace) struct PageAccess {
    pub(in crate::workspace::library) scope: Option<flux_board::BoardPermissionScope>,
    pub(in crate::workspace::library) html: String,
    pub(in crate::workspace::library) gate: flux_board::BoardAccess,
    pub(in crate::workspace::library) request: Option<(u64, u32)>,
    pub(in crate::workspace::library) in_flight: bool,
    pub(in crate::workspace::library) panel_open: bool,
    pub(in crate::workspace::library) shown: Option<Instant>,
    pub(in crate::workspace::library) last_issue: Option<flux_board::NetworkIssue>,
    pub(in crate::workspace::library) allow_timer: Option<gpui::Task<()>>,
}
