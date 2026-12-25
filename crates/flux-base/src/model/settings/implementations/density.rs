use crate::model::settings::Density;

impl Density {
    pub fn key(self) -> &'static str {
        match self {
            Density::Spacious => "spacious",
            Density::Compact => "compact",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "spacious" => Some(Density::Spacious),
            "compact" => Some(Density::Compact),
            _ => None,
        }
    }
}
