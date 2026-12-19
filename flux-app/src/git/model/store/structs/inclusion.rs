use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// What the next commit includes: the user's choices over the defaults (a tracked change is in, an
/// untracked file is out — the caller passes the default of each file). Hunks are keyed by their
/// line range in the HEAD version, which stays put while HEAD does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inclusion {
    pub(in crate::git::model::store) included: HashMap<PathBuf, bool>,
    pub(in crate::git::model::store) excluded_hunks: HashMap<PathBuf, HashSet<(u32, u32)>>,
}
