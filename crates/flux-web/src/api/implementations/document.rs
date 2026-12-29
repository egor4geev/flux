use crate::{Command, Document};
use serde_json::Value;

impl Document {
    pub const MAX_HTML_BYTES: usize = 8 * 1024 * 1024;

    pub fn new(html: String, data: Value) -> Result<Self, &'static str> {
        if html.len() > Self::MAX_HTML_BYTES || html.trim().is_empty() {
            return Err("Missing or oversized HTML");
        }
        Command::Data { data: &data }.encode()?;
        Ok(Self {
            preview: None,
            html: html.into(),
            data: data.into(),
        })
    }

    /// Only a live, human-opened document carries this grant. HTML cannot recreate it.
    pub fn preview(&self) -> Option<&crate::PreviewTarget> {
        self.preview.as_ref()
    }

    pub fn html(&self) -> &str {
        &self.html
    }
    pub fn data(&self) -> &Value {
        &self.data
    }

    pub fn update(&mut self, data: Value) -> Result<(), &'static str> {
        Command::Data { data: &data }.encode()?;
        self.data = data.into();
        Ok(())
    }
}
