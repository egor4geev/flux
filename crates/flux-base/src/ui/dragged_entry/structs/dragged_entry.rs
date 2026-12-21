use std::path::PathBuf;

use gpui::SharedString;

/// A file-tree row being dragged; also renders the floating label next to the cursor.
#[derive(Debug, Clone)]
pub struct DraggedEntry {
    pub path: PathBuf,
    pub name: SharedString,
    pub is_dir: bool,
}
