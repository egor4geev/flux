use crate::model::history::SessionPlace;

impl SessionPlace {
    pub(in crate::model::history) fn key(self) -> &'static str {
        match self {
            SessionPlace::Editor => "editor",
        }
    }

    pub(in crate::model::history) fn from_key(key: &str) -> Option<Self> {
        match key {
            "panel" | "editor" => Some(SessionPlace::Editor),
            _ => None,
        }
    }
}
