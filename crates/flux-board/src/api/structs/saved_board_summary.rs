use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::api::gallery::BoardCategory;

/// Metadata of one saved board supplied by storage (3.1) to the gallery (3.2).
///
/// Contains no HTML payload and requires no active web engine; snapshots are loaded lazily
/// through [`BoardSnapshotLoader`](crate::api::gallery::BoardSnapshotLoader).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBoardSummary {
    /// Stable board identifier (UTF-8, up to 128 bytes).
    pub id: String,
    /// Human-readable title displayed on cards and in the list.
    pub title: String,
    /// Project directory this board belongs to, or `None` when shared across all projects.
    pub project_path: Option<PathBuf>,
    /// Display name of the project (or the originating project when shared).
    pub project_name: String,
    /// When the board was saved, in Unix seconds (UTC).
    pub saved_at_unix: i64,
    /// When the board's underlying data was captured, in Unix seconds (UTC), if time-sensitive.
    pub data_at_unix: Option<i64>,
    /// Plain extracted text of the board's contents for full-text search.
    #[serde(default)]
    pub search_text: String,
    /// Opaque key identifying the cached snapshot revision for lazy loading.
    pub snapshot_key: Option<String>,
    /// Visual kind for the Kind filter and icon placeholder.
    #[serde(default)]
    pub category: BoardCategory,
    /// Optional identifier of the agent that created the board (`"claude"`, `"gemini"`, `"codex"`).
    #[serde(default)]
    pub agent_id: Option<String>,
    /// Optional display label of the agent (falls back to resolving `agent_id`).
    #[serde(default)]
    pub agent_name: Option<String>,
    /// Optional title of the chat where the board was created.
    #[serde(default)]
    pub chat_title: Option<String>,
    /// Optional last-opened timestamp in Unix seconds (UTC); falls back to `saved_at_unix`.
    #[serde(default)]
    pub opened_at_unix: Option<i64>,
    /// Optional natural board dimensions `(width, height)` for wall aspect-ratio packing.
    #[serde(default)]
    pub aspect_size: Option<(u32, u32)>,
    /// Whether the board is a standalone web page (renders with a bright document canvas).
    #[serde(default)]
    pub is_site: bool,
}
