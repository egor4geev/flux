//! A theme that may be chosen (`base::theme`).

use gpui::SharedString;

use crate::base::api::Appearance;

/// A theme that may be chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeInfo {
    pub name: SharedString,
    pub appearance: Appearance,
    /// The plugin that brings it; none for the fallback in the code.
    pub plugin: Option<SharedString>,
}
