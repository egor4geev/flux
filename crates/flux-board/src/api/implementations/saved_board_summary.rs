use std::path::PathBuf;

use crate::api::gallery::{BoardCategory, SavedBoardSummary};

/// Default board aspect dimensions `(900, 640)` matching the prototype.
const DEFAULT_ASPECT: (u32, u32) = (900, 640);
/// Minimum and maximum aspect ratio `(width / height)` allowed in wall row packing.
const MIN_RATIO: f32 = 0.45;
const MAX_RATIO: f32 = 2.1;

impl SavedBoardSummary {
    /// Constructs a board summary with the required 3.1 storage contract fields.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        project_path: Option<PathBuf>,
        project_name: impl Into<String>,
        saved_at_unix: i64,
        data_at_unix: Option<i64>,
        search_text: impl Into<String>,
        snapshot_key: Option<String>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            project_path,
            project_name: project_name.into(),
            saved_at_unix,
            data_at_unix,
            search_text: search_text.into(),
            snapshot_key,
            category: BoardCategory::Board,
            agent_id: None,
            agent_name: None,
            chat_title: None,
            opened_at_unix: None,
            aspect_size: None,
            is_site: false,
        }
    }

    pub fn with_category(mut self, category: BoardCategory) -> Self {
        self.category = category;
        self
    }

    pub fn with_agent(mut self, id: impl Into<String>, name: impl Into<String>) -> Self {
        self.agent_id = Some(id.into());
        self.agent_name = Some(name.into());
        self
    }

    pub fn with_chat_title(mut self, title: impl Into<String>) -> Self {
        self.chat_title = Some(title.into());
        self
    }

    pub fn with_opened_at(mut self, opened_at_unix: i64) -> Self {
        self.opened_at_unix = Some(opened_at_unix);
        self
    }

    pub fn with_aspect_size(mut self, width: u32, height: u32) -> Self {
        self.aspect_size = Some((width.max(1), height.max(1)));
        self
    }

    pub fn with_site(mut self, is_site: bool) -> Self {
        self.is_site = is_site;
        self
    }

    /// True when the board is visible across all projects (`project_path` is `None`).
    pub fn is_shared(&self) -> bool {
        self.project_path.is_none()
    }

    /// Clamped width-to-height ratio used by justified wall row packing.
    pub fn aspect_ratio(&self) -> f32 {
        let (w, h) = self.aspect_size.unwrap_or(DEFAULT_ASPECT);
        let ratio = w.max(1) as f32 / h.max(1) as f32;
        ratio.clamp(MIN_RATIO, MAX_RATIO)
    }

    /// Last-opened timestamp, falling back to `saved_at_unix` when never opened separately.
    pub fn effective_opened_at(&self) -> i64 {
        self.opened_at_unix.unwrap_or(self.saved_at_unix)
    }

    /// Resolved agent display name for labels and search.
    pub fn resolved_agent_name(&self) -> Option<&str> {
        if let Some(name) = self.agent_name.as_deref().filter(|s| !s.is_empty()) {
            return Some(name);
        }
        match self.agent_id.as_deref()? {
            "claude" => Some("Claude"),
            "gemini" => Some("Gemini"),
            "codex" | "chatgpt" => Some("ChatGPT"),
            other if !other.is_empty() => Some(other),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_contract_serde_roundtrip_and_aspect_clamping() {
        let summary = SavedBoardSummary::new(
            "b-1",
            "Revenue",
            None,
            "polka",
            1_700_000_000,
            Some(1_699_900_000),
            "total 4.42M",
            Some("snap-1".into()),
        )
        .with_category(BoardCategory::Dashboard)
        .with_agent("claude", "Claude")
        .with_aspect_size(4000, 100);

        assert!(summary.is_shared());
        assert_eq!(summary.effective_opened_at(), 1_700_000_000);
        assert!((summary.aspect_ratio() - MAX_RATIO).abs() < f32::EPSILON);

        let json = serde_json::to_string(&summary).unwrap();
        let back: SavedBoardSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(back, summary);

        let narrow = summary.with_aspect_size(100, 4000);
        assert!((narrow.aspect_ratio() - MIN_RATIO).abs() < f32::EPSILON);
    }
}
