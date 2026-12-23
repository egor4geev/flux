use std::collections::HashSet;
use std::path::PathBuf;

use gpui::Entity;

use crate::git::GitStore;

/// The project as the file finder sees it when it opens. The paths are inside the root.
pub(in crate::search::ui::file_finder) struct ProjectFiles {
    pub(in crate::search::ui::file_finder) root: PathBuf,
    /// The files offered first with an empty query.
    pub(in crate::search::ui::file_finder) recent: Vec<PathBuf>,
    /// The files in tabs.
    pub(in crate::search::ui::file_finder) open: HashSet<PathBuf>,
    pub(in crate::search::ui::file_finder) git: Entity<GitStore>,
}
