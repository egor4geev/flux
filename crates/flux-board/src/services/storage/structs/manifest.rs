use serde::{Deserialize, Serialize};

use crate::{BoardSource, SavedBoardSummary};

#[derive(Serialize, Deserialize)]
pub(in crate::services::storage) struct Manifest {
    pub(in crate::services::storage) version: u32,
    pub(in crate::services::storage) revision: u64,
    pub(in crate::services::storage) summary: SavedBoardSummary,
    pub(in crate::services::storage) source: BoardSource,
    pub(in crate::services::storage) html_bytes: usize,
    pub(in crate::services::storage) data_bytes: usize,
    pub(in crate::services::storage) png_bytes: Option<usize>,
}
