use serde::Deserialize;

/// The color of a preset's badge, one of the theme's shades.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BadgeHue {
    #[default]
    Accent,
    Blue,
    Green,
    Orange,
    Teal,
    Cyan,
    Amber,
}
