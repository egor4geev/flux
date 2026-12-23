/// What the popup shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// What can be switched.
    Root,
    Theme,
    /// Light, dark, or as the system is.
    Appearance,
    Landscape,
    /// The look of the window: Islands or Flat (part 10.4).
    Style,
    /// How tall the rows are.
    Density,
    /// The scale of the interface.
    Scale,
    FileIcons,
    Language,
}
