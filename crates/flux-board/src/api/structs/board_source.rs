use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Original chat identity, retained even when a board becomes visible in all projects.
/// These are lookup hints. The chat or its project may no longer exist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardSource {
    pub project: PathBuf,
    pub agent_id: String,
    pub session_id: Option<String>,
    /// Chat-local page name, distinct from the UUID used by the gallery.
    pub board_id: String,
}
