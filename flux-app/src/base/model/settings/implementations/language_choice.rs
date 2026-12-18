use crate::base::model::settings::LanguageChoice;

impl LanguageChoice {
    pub fn key(self) -> &'static str {
        match self {
            LanguageChoice::System => "system",
            LanguageChoice::English => "en",
            LanguageChoice::Russian => "ru",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "system" => Some(LanguageChoice::System),
            "en" => Some(LanguageChoice::English),
            "ru" => Some(LanguageChoice::Russian),
            _ => None,
        }
    }
}
