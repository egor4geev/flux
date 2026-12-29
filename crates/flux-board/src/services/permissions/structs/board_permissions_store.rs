use std::path::PathBuf;

/// Persistent exact-URL board grant store. Never stores plaintext URLs, query values, or tokens.
#[derive(Clone, Debug)]
pub struct BoardPermissionsStore {
    pub(in crate::services::permissions) path: Option<PathBuf>,
}
