use std::path::PathBuf;

pub(in crate::services::install) struct Lock {
    pub(in crate::services::install) path: PathBuf,
}
