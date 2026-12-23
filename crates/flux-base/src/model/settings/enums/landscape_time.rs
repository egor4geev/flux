/// The time of day the landscapes show; it never changes the theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LandscapeTime {
    /// By the clock of this computer.
    #[default]
    Auto,
    Morning,
    Day,
    Evening,
    Night,
}
