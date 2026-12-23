//! The areas of tabs between the tool islands.

/// Where a tab stands: the editor area is up to three columns of tabs side by side, and the center
/// one is always there (release 0.10.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum TabArea {
    Left,
    #[default]
    Center,
    Right,
}
