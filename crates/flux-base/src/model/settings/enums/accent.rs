/// The color of the buttons, the selection and the links (Settings → Appearance).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Accent {
    /// The theme's own.
    #[default]
    Theme,
    /// The one chosen for the whole system.
    System,
    /// The user's color, `0xRRGGBB`.
    Color(u32),
}
