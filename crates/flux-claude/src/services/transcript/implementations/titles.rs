use serde_json::Value;

use crate::services::transcript::Titles;

impl Titles {
    pub(in crate::services::transcript) fn read(&mut self, line: &Value) {
        let text = |key: &str| {
            line[key]
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_string)
        };
        match line["type"].as_str() {
            Some("custom-title") => self.custom = text("customTitle").or(self.custom.take()),
            Some("ai-title") => self.ai = text("aiTitle").or(self.ai.take()),
            Some("summary") => self.summary = text("summary").or(self.summary.take()),
            _ => {}
        }
    }

    pub(in crate::services::transcript) fn best(&self) -> Option<String> {
        self.custom
            .clone()
            .or_else(|| self.ai.clone())
            .or_else(|| self.summary.clone())
    }
}
