//! When a menu item shows.

use serde::Deserialize;

/// When a menu item shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MenuWhen {
    /// The editor has a selection.
    Selection,
    /// The menu is on a file (the tree, a tab).
    File,
    /// The menu is on a folder (the tree).
    Folder,
}
