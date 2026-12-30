use std::collections::HashMap;
use std::path::PathBuf;

/// Project paths as seen by the runner and by the editor.
pub(in crate::model::parsing) struct Paths {
    pub(in crate::model::parsing) root: PathBuf,
    pub(in crate::model::parsing) cwd: PathBuf,
    pub(in crate::model::parsing) canonical: PathBuf,
    pub(in crate::model::parsing) stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(in crate::model::parsing) checked: HashMap<PathBuf, Option<PathBuf>>,
}
