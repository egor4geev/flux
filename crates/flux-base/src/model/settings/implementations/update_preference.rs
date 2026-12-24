use crate::model::settings::UpdatePreference;

impl UpdatePreference {
    pub fn key(self) -> &'static str {
        match self {
            UpdatePreference::Ask => "ask",
            UpdatePreference::Merge => "merge",
            UpdatePreference::Rebase => "rebase",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "ask" => Some(UpdatePreference::Ask),
            "merge" => Some(UpdatePreference::Merge),
            "rebase" => Some(UpdatePreference::Rebase),
            _ => None,
        }
    }
}
