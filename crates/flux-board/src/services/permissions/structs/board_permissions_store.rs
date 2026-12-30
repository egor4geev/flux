use std::path::PathBuf;

/// Sites the user always allows, per board. Never holds paths, query values or keys.
#[derive(Clone, Debug)]
pub struct BoardPermissionsStore {
    pub(in crate::services::permissions) path: Option<PathBuf>,
}
