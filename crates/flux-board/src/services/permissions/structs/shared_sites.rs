use crate::services::permissions::structs::board_permissions_store::BoardPermissionsStore;

/// The common list: the sites every board may open, as the file has them. Kept in memory, since the
/// pages and Settings read it while they draw. Whoever shows it observes this global.
pub struct SharedSites {
    pub(in crate::services::permissions) store: BoardPermissionsStore,
    pub(in crate::services::permissions) sites: Vec<String>,
}
