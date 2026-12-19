use gpui::SharedString;

use crate::base::model::icon_themes::{Defaults, Rules};

/// A set of file icons, read from a plugin's file.
#[derive(Debug, Clone)]
pub struct IconTheme {
    pub name: SharedString,
    /// The plugin that brings it: its SVGs are its files.
    pub plugin: SharedString,
    pub(in crate::base::model::icon_themes) defaults: Defaults,
    pub(in crate::base::model::icon_themes) rules: Rules,
}
