/// The welcome guide (part 10.7, `crate::welcome`).
#[derive(Debug, Clone, PartialEq)]
pub struct WelcomeSettings {
    /// After an update to a new minor version, What's New shows once ("Show after updates").
    pub whats_new: bool,
}
