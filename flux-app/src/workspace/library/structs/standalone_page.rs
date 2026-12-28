use flux_web::NativePage;
pub(in crate::workspace::library) struct StandalonePage {
    pub(in crate::workspace) access: crate::workspace::library::PageAccess,
    pub(in crate::workspace::library) page: NativePage,
    pub(in crate::workspace::library) ready: bool,
    pub(in crate::workspace::library) palette: [u32; 7],
    pub(in crate::workspace::library) dark: bool,
}
