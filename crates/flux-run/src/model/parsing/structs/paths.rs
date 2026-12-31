use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Project paths as seen by the runner and by the editor.
pub(in crate::model::parsing) struct Paths {
    pub(in crate::model::parsing) root: PathBuf,
    pub(in crate::model::parsing) cwd: PathBuf,
    pub(in crate::model::parsing) canonical: PathBuf,
    /// The project's folder as the output may spell it, when it has a space or another sign that
    /// ends a path in a text.
    pub(in crate::model::parsing) spaced: Arc<[String]>,
    pub(in crate::model::parsing) stop: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(in crate::model::parsing) checked: RefCell<HashMap<PathBuf, Option<PathBuf>>>,
}
