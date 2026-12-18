use crate::base::model::settings::OpenProjectIn;

impl OpenProjectIn {
    pub fn key(self) -> &'static str {
        match self {
            OpenProjectIn::Ask => "ask",
            OpenProjectIn::ThisWindow => "this-window",
            OpenProjectIn::NewWindow => "new-window",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "ask" => Some(OpenProjectIn::Ask),
            "this-window" => Some(OpenProjectIn::ThisWindow),
            "new-window" => Some(OpenProjectIn::NewWindow),
            _ => None,
        }
    }
}
