use crate::services::watch::Watcher;

/// A server's registrations of watched files, by id.
#[derive(Debug, Default)]
pub(crate) struct Watchers {
    pub(in crate::services::watch) registrations: Vec<(String, Vec<Watcher>)>,
}
