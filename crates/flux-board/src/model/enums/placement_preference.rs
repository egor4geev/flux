use serde::{Deserialize, Serialize};

/// Preferred open placement when the user opens or restores the board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementPreference {
    /// Side in a wide chat (>= 800 pt), Top in a narrow chat (< 800 pt).
    #[default]
    Auto,
    Side,
    Top,
}
