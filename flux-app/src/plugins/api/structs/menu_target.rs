use std::path::PathBuf;

use flux_plugin::manifest::MenuLocation;

/// What a context menu is opened on.
pub(crate) struct MenuTarget {
    pub location: MenuLocation,
    /// The editor has a selection (the editor's menu).
    pub selection: bool,
    /// The files and folders: the rows selected in the tree, a tab's file, the document's file.
    pub paths: Vec<PathBuf>,
}
