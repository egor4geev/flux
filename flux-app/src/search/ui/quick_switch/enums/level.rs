/// What the popup shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// What can be switched.
    Root,
    Theme,
    /// The look of the window: Islands or Flat (part 10.4).
    Style,
    FileIcons,
    Language,
}
