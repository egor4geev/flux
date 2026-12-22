#[cfg(doc)]
use crate::model::fuzzy::PathInjector;

use std::sync::Arc;

use nucleo::{Matcher, Nucleo};

/// Fuzzy search over a large list of paths (file search). Paths are added through a
/// [`PathInjector`] from any thread, matching runs on nucleo's threads; results are collected by
/// [`tick`](Self::tick), which should be called after every `notify` and after the query changes.
/// The score takes `/` boundaries into account (as for paths in fzf).
pub struct PathMatcher {
    pub(in crate::model::fuzzy) nucleo: Nucleo<Arc<str>>,
    /// For the positions of matched characters in the shown rows.
    pub(in crate::model::fuzzy) matcher: Matcher,
    pub(in crate::model::fuzzy) query: String,
    pub(in crate::model::fuzzy) running: bool,
}
