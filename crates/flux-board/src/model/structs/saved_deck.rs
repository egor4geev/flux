use serde::{Deserialize, Serialize};

use crate::{Placement, PlacementPreference, SavedBoard};

/// Persisted board deck of one chat session across tab close/reopen and restarts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedDeck {
    pub boards: Vec<SavedBoard>,
    #[serde(default)]
    pub current_id: Option<String>,
    #[serde(default)]
    pub placement: Placement,
    #[serde(default)]
    pub preference: PlacementPreference,
    #[serde(default)]
    pub rest: Placement,
    #[serde(default = "crate::model::implementations::deck::default_auto_open")]
    pub auto_open: bool,
    #[serde(default)]
    pub has_news: bool,
    #[serde(default)]
    pub side_fraction: Option<f32>,
    #[serde(default)]
    pub top_fraction: Option<f32>,
}
