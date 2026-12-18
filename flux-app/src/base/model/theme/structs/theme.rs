use gpui::SharedString;

use crate::base::api::Appearance;
use crate::base::model::theme::{SyntaxStyle, TerminalColors, UiColors};

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// The name people choose it by, also its key in the settings: "Flux Night".
    pub name: SharedString,
    pub appearance: Appearance,
    pub ui: UiColors,
    pub terminal: TerminalColors,
    /// Highlight scopes: names like tree-sitter captures (`keyword`, `function.method`). A general
    /// name covers the specific ones: `function` also applies to `function.method` if the latter
    /// has no entry of its own.
    pub syntax: Vec<(String, SyntaxStyle)>,
}
