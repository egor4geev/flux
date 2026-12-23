use crate::model::settings::{LandscapeScene, LandscapeTime};

/// The landscapes behind the start page and the empty screens (`landscape`, release 0.10.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LandscapeSettings {
    pub scene: LandscapeScene,
    pub time: LandscapeTime,
    /// Birds and drifting layers; off, the picture stays still. macOS's "Reduce motion" and
    /// [`AppearanceSettings::animations`] turn it off too.
    ///
    /// [`AppearanceSettings::animations`]: crate::model::settings::AppearanceSettings::animations
    pub motion: bool,
}
