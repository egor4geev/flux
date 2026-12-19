use std::collections::HashMap;
use std::path::PathBuf;

/// Favorite branches per repository (by its common git directory), saved in
/// `~/Library/Application Support/flux/git-favorites.json` (`FLUX_GIT_FAVORITES_FILE` — another
/// file; in a scenario without it — in memory). A repository nobody starred anything in has
/// `main`, `master` and their `origin/` branches as favorites, as JetBrains IDEs do.
#[derive(Debug, Default)]
pub(in crate::git::model::store) struct Favorites {
    pub(in crate::git::model::store) by_repo: HashMap<String, Vec<String>>,
    pub(in crate::git::model::store) path: Option<PathBuf>,
}
