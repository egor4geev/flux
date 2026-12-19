use std::collections::HashMap;
use std::path::PathBuf;

use flux_search::FuzzyMatch;
use gpui::WeakEntity;

use crate::project::model::task_contexts::Saved;
use crate::workspace::Workspace;

pub(in crate::project::model::task_contexts) struct ContextList {
    pub(in crate::project::model::task_contexts) workspace: WeakEntity<Workspace>,
    pub(in crate::project::model::task_contexts) root: PathBuf,
    /// The plugins' names by id: the owner of a plugin's context.
    pub(in crate::project::model::task_contexts) names: HashMap<String, String>,
    pub(in crate::project::model::task_contexts) contexts: Vec<Saved>,
    pub(in crate::project::model::task_contexts) matches: Vec<FuzzyMatch>,
    pub(in crate::project::model::task_contexts) query: String,
    pub(in crate::project::model::task_contexts) now: i64,
}
