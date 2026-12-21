use notify::RecommendedWatcher;

/// Watcher for the project root; watching stops when it is dropped.
pub struct Watcher {
    pub(in crate::services::watch) _watcher: RecommendedWatcher,
}
