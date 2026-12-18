//! Which appearance a theme is made for (`base::theme`).

/// Which macOS appearance a theme is made for: the window's glass and the choice of a theme when it
/// follows the system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}
