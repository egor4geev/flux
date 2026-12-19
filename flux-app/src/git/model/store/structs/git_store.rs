use std::collections::HashSet;
use std::path::PathBuf;

use gpui::{SharedString, WeakEntity};

use crate::editor::Editor;
use crate::git::model::store::{CommitTemplate, Favorites, GitRepo, Inclusion, StatusIndex};

/// The git hub of a window; recreated with the project root.
pub struct GitStore {
    pub(in crate::git::model::store) root: Option<PathBuf>,
    pub(in crate::git::model::store) repos: Vec<GitRepo>,
    pub(in crate::git::model::store) index: StatusIndex,
    /// Repositories are being looked for (in the background).
    pub(in crate::git::model::store) discovering: bool,
    /// The branch read from `.git/HEAD` when the store was made: the title bar shows it until the
    /// first status arrives.
    pub(in crate::git::model::store) initial_branch: Option<SharedString>,
    /// Registered editors: they get the HEAD version of their document.
    pub(in crate::git::model::store) editors: Vec<WeakEntity<Editor>>,
    pub(in crate::git::model::store) registered: HashSet<gpui::EntityId>,
    /// What the commit includes: the user's checkbox choices.
    pub(in crate::git::model::store) inclusion: Inclusion,
    /// The operation in progress, for the status bar: "Committing…", "Pushing 45%".
    pub(in crate::git::model::store) activity: Option<SharedString>,
    /// Favorite branches of the repositories (the branches popup's stars).
    pub(in crate::git::model::store) favorites: Favorites,
    /// The plugins' commit message templates (API 0.3), the latest last: the commit window offers
    /// the latest one (part 10.3).
    pub(in crate::git::model::store) commit_templates: Vec<CommitTemplate>,
}
