/// A page of Appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Theme,
    /// The look of the window and its scale (part 10.4).
    Interface,
    FileIcons,
    Language,
}
