use crate::model::settings::LandscapeTime;

impl LandscapeTime {
    /// The times in the order they are offered.
    pub const ALL: [LandscapeTime; 5] = [
        LandscapeTime::Auto,
        LandscapeTime::Morning,
        LandscapeTime::Day,
        LandscapeTime::Evening,
        LandscapeTime::Night,
    ];

    pub fn key(self) -> &'static str {
        match self {
            LandscapeTime::Auto => "auto",
            LandscapeTime::Morning => "morning",
            LandscapeTime::Day => "day",
            LandscapeTime::Evening => "evening",
            LandscapeTime::Night => "night",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|time| time.key() == key)
    }
}
