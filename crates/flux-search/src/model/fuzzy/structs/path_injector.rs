#[cfg(doc)]
use crate::model::fuzzy::PathMatcher;

use std::sync::Arc;

use nucleo::Injector;

/// Feeds a [`PathMatcher`]. Cheap to clone and to send to other threads; while at least one clone
/// is alive, [`PathMatcher::is_running`] considers the list to be still growing.
#[derive(Clone)]
pub struct PathInjector {
    pub(in crate::model::fuzzy) injector: Injector<Arc<str>>,
}
