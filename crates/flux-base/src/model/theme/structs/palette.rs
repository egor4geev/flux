/// A palette of Flux: a light and a dark theme that go together, under one name in the settings.
/// Changing the palette changes the pair and keeps the mode: light, dark, or as the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub name: &'static str,
    /// The names of its themes.
    pub light: &'static str,
    pub dark: &'static str,
}
