use std::{collections::HashMap, path::PathBuf};
#[derive(Default)]
pub(in crate::services::session) struct Paths {
    pub(in crate::services::session) root: PathBuf,
    pub(in crate::services::session) real: PathBuf,
    pub(in crate::services::session) outgoing: HashMap<PathBuf, PathBuf>,
    pub(in crate::services::session) incoming: HashMap<PathBuf, PathBuf>,
    pub(in crate::services::session) modules: HashMap<PathBuf, bool>,
}
