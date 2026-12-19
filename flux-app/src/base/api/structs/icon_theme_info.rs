//! An icon set that may be chosen (`base::icon_themes`).

use gpui::SharedString;

/// A set that may be chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct IconThemeInfo {
    pub name: SharedString,
    pub plugin: SharedString,
}
