use crate::base::model::settings::UiStyle;

impl UiStyle {
    pub fn key(self) -> &'static str {
        match self {
            UiStyle::Islands => "islands",
            UiStyle::Flat => "flat",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "islands" => Some(UiStyle::Islands),
            "flat" => Some(UiStyle::Flat),
            _ => None,
        }
    }
}
