use crate::welcome::ui::guide::Tour;

/// A slide of the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slide {
    /// The greeting, the interface language and the landscape.
    Welcome,
    /// The scheme, the landscape, the look of the panels, the density, the scale.
    Appearance,
    /// What a project opens with: the agents or the files.
    Opening,
    /// The languages: their plugins from the catalog.
    Languages,
    /// The coding agents: found, signed in, the default one.
    Agents,
    Tour(Tour),
    /// The keys to remember.
    Shortcuts,
    /// "All set": open a folder, the recent projects.
    Finish,
}
