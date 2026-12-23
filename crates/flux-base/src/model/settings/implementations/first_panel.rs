use crate::model::settings::FirstPanel;

impl FirstPanel {
    pub fn key(self) -> &'static str {
        match self {
            FirstPanel::Agents => "agents",
            FirstPanel::Files => "files",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "agents" => Some(FirstPanel::Agents),
            "files" => Some(FirstPanel::Files),
            _ => None,
        }
    }
}
