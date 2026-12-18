use crate::base::model::settings::MarkdownLayout;

impl MarkdownLayout {
    pub fn key(self) -> &'static str {
        match self {
            MarkdownLayout::Editor => "editor",
            MarkdownLayout::Split => "split",
            MarkdownLayout::Preview => "preview",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "editor" => Some(MarkdownLayout::Editor),
            "split" => Some(MarkdownLayout::Split),
            "preview" => Some(MarkdownLayout::Preview),
            _ => None,
        }
    }
}
