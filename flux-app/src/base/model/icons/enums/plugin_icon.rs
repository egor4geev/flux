use gpui::SharedString;

use crate::base::model::icons::{FileIcon, IconName};

/// An icon a plugin names (the `ui` interface, a tool window in the manifest).
#[derive(Clone, Debug, PartialEq)]
pub enum PluginIcon {
    /// A built-in icon by its file name: "refresh", "expand-all".
    Builtin(IconName),
    /// A full-color brand asset ("gemini"): rendered via `img`, never tinted.
    Brand(SharedString),
    /// The icon of a file type ("file:main.rs") or a folder ("folder", "folder-open"), in its own
    /// color.
    File(FileIcon),
    /// An SVG of the plugin's folder ("icons/todo.svg"), as an asset path.
    Asset(SharedString),
}
