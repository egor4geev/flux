use gpui::SharedString;

/// A color scheme: a light and a dark theme that go together, or a theme alone.
#[derive(Debug, Clone, PartialEq)]
pub struct Scheme {
    /// "Graphite" of "Graphite Light" and "Graphite Dark"; a theme alone gives its own name.
    pub name: SharedString,
    pub light: Option<SharedString>,
    pub dark: Option<SharedString>,
    /// The plugin that brings it; `None` — it is in the code.
    pub plugin: Option<SharedString>,
}
