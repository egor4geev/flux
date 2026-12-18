use crate::welcome::ui::guide::Tour;

/// A slide of the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slide {
    /// The greeting and the interface language.
    Welcome,
    /// The theme, the look of the window, the scale.
    Appearance,
    /// The languages: their plugins from the catalog.
    Languages,
    /// Claude Code: found, signed in.
    Claude,
    Tour(Tour),
    /// The keys to remember.
    Shortcuts,
    /// "All set": open a folder, the recent projects.
    Finish,
}
