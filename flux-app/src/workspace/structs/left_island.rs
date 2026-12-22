use gpui::SharedString;

use crate::plugins::ToolKey;

/// What the left island shows: the tree (cmd-1), the commit window in its place (⌘0, ⌘K), the
/// Claude console (⌘Esc, part «Пульт Claude») or a plugin's window (`location = "left"`, API 0.5)
/// over them — and what comes back when the one on top goes. Whether the tree and the commit
/// window exist is the workspace's: the transitions that depend on it are told.
pub(in crate::workspace) struct LeftIsland {
    /// The tree is shown (cmd-1).
    pub(in crate::workspace) tree: bool,
    /// The commit window: in the left island instead of the tree.
    pub(in crate::workspace) commit: bool,
    /// The tree was shown when the commit window took its place: hiding the commit window brings it
    /// back.
    pub(in crate::workspace) tree_before_commit: bool,
    /// The Claude console in the left island instead of the tree or the commit window.
    pub(in crate::workspace) console: bool,
    /// What the left island showed before the console took it (the tree, the commit window):
    /// hiding the console brings it back.
    pub(in crate::workspace) before_console: (bool, bool),
    /// A plugin's window of the left island in place of the tree or the commit window; the console
    /// comes over it and goes back to it.
    pub(in crate::workspace) plugin: Option<ToolKey>,
    /// What the left island showed before the plugin's window took it (the tree, the commit
    /// window): hiding the window brings it back.
    pub(in crate::workspace) before_plugin: (bool, bool),
    /// The plugin's window the project's state had on the left (plugin, window): shown once the
    /// plugins are found.
    pub(in crate::workspace) pending_plugin: Option<(SharedString, SharedString)>,
}
