use notify::RecommendedWatcher;

/// Watches a repository until dropped.
pub struct RepoWatcher {
    pub(in crate::services::watch) _watchers: Vec<RecommendedWatcher>,
}
