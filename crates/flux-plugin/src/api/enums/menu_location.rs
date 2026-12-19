//! Which context menu.

use serde::Deserialize;

/// Which context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MenuLocation {
    /// The editor's (the right button over the text, ⇧F10).
    Editor,
    /// The project tree's.
    Tree,
    /// A tab's.
    Tab,
}
