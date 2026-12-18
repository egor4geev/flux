use std::path::PathBuf;
use std::sync::Arc;

/// The row the selection is on, found again when the rows change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::search::ui::project_search) enum Pick {
    Line(PathBuf, usize),
    Named(Arc<str>),
    More,
}
