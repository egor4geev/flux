use std::path::PathBuf;

use gpui::SharedString;

/// The row being dragged; it also serves as the label next to the cursor (icon and name).
#[derive(Debug, Clone)]
pub(crate) struct DraggedEntry {
    pub(crate) path: PathBuf,
    pub(in crate::project::ui::file_tree) name: SharedString,
    pub(in crate::project::ui::file_tree) is_dir: bool,
}
