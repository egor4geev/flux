use gpui::SharedString;

/// The icon a language plugin gives to its files.
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageIcon {
    pub plugin: SharedString,
    pub extensions: Vec<String>,
    pub file_names: Vec<String>,
    /// Patterns of file names (`*.component.html`, plugin API 0.4).
    pub file_patterns: Vec<String>,
    /// The SVG in the plugin's folder.
    pub icon: String,
    /// A shade of the theme's palette ("orange", "text-muted") or "#rrggbb"; none — the default
    /// color of files.
    pub color: Option<String>,
}
