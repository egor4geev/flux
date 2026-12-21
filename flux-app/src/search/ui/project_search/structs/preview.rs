use std::path::PathBuf;

use gpui::{Entity, SharedString, Task};

use crate::editor::Editor;

/// Preview of the selected match: its file in a read-only editor.
#[derive(Default)]
pub(in crate::search::ui::project_search) struct Preview {
    /// The file being shown (path relative to the root) and its editor.
    pub(in crate::search::ui::project_search) shown: Option<(PathBuf, Entity<Editor>)>,
    /// The file currently being read; while it is being read, the previous one stays visible.
    pub(in crate::search::ui::project_search) loading: Option<PathBuf>,
    /// A message in place of the file: it is too large or could not be read.
    pub(in crate::search::ui::project_search) message: Option<(PathBuf, SharedString)>,
    /// Background read; a new read replaces (cancels) the previous one.
    pub(in crate::search::ui::project_search) _task: Option<Task<()>>,
}
