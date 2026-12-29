use flux_web::NativePage;
use gpui::Task;

pub(in crate::workspace::library) struct StandalonePage {
    pub(in crate::workspace) access: crate::workspace::library::PageAccess,
    pub(in crate::workspace) page: NativePage,
    pub(in crate::workspace) ready: bool,
    pub(in crate::workspace) palette: [u32; 7],
    pub(in crate::workspace) dark: bool,
    pub(in crate::workspace) snapshot_pending: bool,
    pub(in crate::workspace) capture_again: bool,
    pub(in crate::workspace) capture_timer: Option<Task<()>>,
}
