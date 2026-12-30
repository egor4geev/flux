use std::time::Instant;

/// Bound to one mounted document. Its requests live only in memory; the sites the user always
/// allows are kept for the board (`scope`) and outlive the page.
#[derive(Default)]
pub(in crate::workspace) struct PageAccess {
    pub(in crate::workspace::library) scope: Option<flux_board::BoardPermissionScope>,
    pub(in crate::workspace::library) access: flux_board::BoardAccess,
    pub(in crate::workspace::library) queue: flux_board::RequestQueue,
    pub(in crate::workspace::library) panel_open: bool,
    pub(in crate::workspace::library) shown: Option<Instant>,
    pub(in crate::workspace::library) last_issue: Option<flux_board::NetworkIssue>,
    pub(in crate::workspace::library) allow_timer: Option<gpui::Task<()>>,
}
